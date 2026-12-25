// SPDX-License-Identifier: MIT OR Apache-2.0
//! `SubAgentTool`: a second `Driver` run started by a tool call. Against mock models, not a provider.

use std::sync::{Arc, Mutex};

use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, PooledCap, Recipe, RunConfig, SessionStore, SpendPool, Spent, StoreError,
    SubAgentTool, TokenCap, ToolDef, ToolHost, ToolOutcome,
};
use rig_core::completion::Usage;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

#[derive(Clone)]
struct Mock(MockCompletionModel);
impl Model for Mock {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    async fn stream(&self, r: ModelRequest) -> Result<ModelStream, ModelError> {
        Ok(ModelStream::from_rig(self.0.stream(r.into_rig())?))
    }
}

/// A store that several drivers share, so a second child over the same session id resumes the first one's saved run.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<MemoryStore>>);
impl SessionStore for Shared {
    fn load(&self, session: &str) -> Result<Option<(u64, String)>, StoreError> {
        self.0.lock().unwrap().load(session)
    }
    fn save(&mut self, session: &str, expected: u64, snapshot: &str) -> Result<u64, StoreError> {
        self.0.lock().unwrap().save(session, expected, snapshot)
    }
}

struct Ping;
impl ToolHost for Ping {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            "ping",
            "ping",
            serde_json::json!({"type":"object","properties":{}}),
        )]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::ok("pong")
    }
}

/// 6 in, 4 out: 10 per model call.
fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

/// A model response that reports no usage at all.
fn silent() -> E {
    E::final_response(Usage::default())
}

fn answer(text: &str) -> Mock {
    Mock(MockCompletionModel::from_stream_turns([vec![
        E::text(text),
        ten(),
    ]]))
}

/// A child that makes one tool call (10 tokens) and then answers (10 more).
fn tool_then(text: &str) -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "ping", serde_json::json!({})), ten()],
        vec![E::text(text), ten()],
    ]))
}

fn tool_with(
    pool: &SpendPool,
    make: impl Fn(&str) -> Option<Recipe<Mock, Ping, Shared>> + 'static,
) -> impl ToolHost {
    SubAgentTool::new("parent", pool.clone(), move |role: &str, _session: &str| {
        make(role)
    })
}

fn recipe(model: Mock, store: &Shared) -> Recipe<Mock, Ping, Shared> {
    Recipe::new(model, Ping, store.clone(), 8)
}

async fn run(t: &mut impl ToolHost, id: &str, args: serde_json::Value) -> ToolOutcome {
    t.call(id, "agent_run", &args).await
}

fn args(task: &str, role: &str) -> serde_json::Value {
    serde_json::json!({"task": task, "role": role})
}

#[tokio::test]
async fn the_childs_answer_is_the_tool_outcome_and_its_session_is_parent_slash_call_id() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |role| {
        (role == "r").then(|| recipe(answer("the answer"), &s))
    });
    let out = run(&mut t, "c1", args("do it", "r")).await;
    assert_eq!(out.text, "the answer");
    assert!(!out.is_error);
    assert!(
        store.load("parent/c1").unwrap().is_some(),
        "the child is stored under <parent>/<call id>"
    );
    assert!(store.load("parent").unwrap().is_none());
}

#[tokio::test]
async fn an_unknown_role_a_wrong_tool_and_missing_arguments_are_errors_and_no_child_runs() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let ran = Arc::new(Mutex::new(0));
    let (s, r) = (store.clone(), ran.clone());
    let mut t = tool_with(&pool, move |role| {
        *r.lock().unwrap() += 1;
        (role == "r").then(|| recipe(answer("x"), &s))
    });
    let unknown = run(&mut t, "c1", args("t", "nope")).await;
    assert!(
        unknown.is_error && unknown.text.contains("nope"),
        "{}",
        unknown.text
    );
    assert!(
        run(&mut t, "c2", serde_json::json!({"role": "r"}))
            .await
            .is_error
    );
    assert!(
        run(&mut t, "c3", serde_json::json!({"task": "t"}))
            .await
            .is_error
    );
    assert!(t.call("c4", "other", &args("t", "r")).await.is_error);
    assert!(store.load("parent/c1").unwrap().is_none());
    assert!(store.load("parent/c4").unwrap().is_none());
    // The control: a known role runs.
    assert!(!run(&mut t, "c5", args("t", "r")).await.is_error);
    // The factory was asked twice (the unknown role and the control): bad arguments and a wrong tool name never reach it.
    assert_eq!(*ran.lock().unwrap(), 2);
}

#[tokio::test]
async fn what_the_child_spent_reaches_the_pool_once() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |_| Some(recipe(tool_then("ok"), &s)));
    let out = run(&mut t, "c1", args("t", "r")).await;
    assert_eq!(out.text, "ok");
    // Two model calls of 10: 20 in the pool, not 40.
    assert_eq!(pool.spent().unwrap().total(), Some(20));
}

#[tokio::test]
async fn a_child_at_its_own_cap_stops_and_the_parent_is_told_and_the_pool_has_what_it_spent() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |_| {
        let mut r = recipe(tool_then("never"), &s);
        r.token_cap = Some(5);
        Some(r)
    });
    // Extra arguments from the model are not read: it cannot raise the cap or pick a model.
    let out = t
        .call(
            "c1",
            "agent_run",
            &serde_json::json!({"task":"t","role":"r","token_cap":1000000,"max_turns":99,"model":"big"}),
        )
        .await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("token cap 5"), "{}", out.text);
    // The first call spent 10 and the cap (5) stopped the child before its second.
    assert_eq!(pool.spent().unwrap().total(), Some(10));
}

#[tokio::test]
async fn a_child_whose_provider_reports_no_usage_is_an_error_not_free() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |_| {
        let m = Mock(MockCompletionModel::from_stream_turns([
            vec![E::tool_call("t1", "ping", serde_json::json!({})), silent()],
            vec![E::text("late"), silent()],
        ]));
        Some(recipe(m, &s))
    });
    let out = run(&mut t, "c1", args("t", "r")).await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("no usage"), "{}", out.text);
}

#[tokio::test]
async fn a_repeated_call_over_the_same_session_resumes_the_saved_child() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let calls = Arc::new(Mutex::new(0u32));
    let c = calls.clone();
    let mut t = tool_with(&pool, move |_| {
        let n = {
            let mut g = c.lock().unwrap();
            *g += 1;
            *g
        };
        // First build: the tool turn, capped at 5 so it stops after one call. Second build (a restart): only the answer is left.
        Some(if n == 1 {
            let mut r = recipe(tool_then("unused"), &s);
            r.token_cap = Some(5);
            r
        } else {
            recipe(answer("finished"), &s)
        })
    });
    let first = run(&mut t, "c1", args("t", "r")).await;
    assert!(first.is_error, "{}", first.text);
    let second = run(&mut t, "c1", args("ignored on resume", "r")).await;
    assert_eq!(second.text, "finished");
    assert!(!second.is_error);
    // 10 for the first run's one model call, 10 for the resumed run's one: what was spent, once each.
    assert_eq!(pool.spent().unwrap().total(), Some(20));
}

#[tokio::test]
async fn a_parent_capped_through_the_pool_stops_after_its_children_spend() {
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let child_runs = Arc::new(Mutex::new(0u32));
    let cr = child_runs.clone();
    let sub = tool_with(&pool, move |_| {
        *cr.lock().unwrap() += 1;
        Some(recipe(answer("c"), &s))
    });
    let parent_model = Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("a1", "agent_run", args("t", "r")), ten()],
        vec![E::tool_call("a2", "agent_run", args("t", "r")), ten()],
        vec![E::text("done"), ten()],
    ]));
    let log = EventLog::default();
    let mut d = Driver::new(
        "parent",
        parent_model,
        sub,
        Shared::default(),
        RunConfig::new(),
    );
    d.set_sink(log.clone());
    d.set_budget(
        PooledCap::new(TokenCap::new(25), pool.clone()),
        Spent::default(),
    );
    let mut run = d.open("go", 8).unwrap();
    // Each model call is 10 and each child 10: before the parent's third call it has spent 20 and its children 20, over the cap of 25.
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    let parent_calls = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::ModelCall { .. }))
        .count();
    assert_eq!(parent_calls, 2);
    assert_eq!(*child_runs.lock().unwrap(), 2);
    assert_eq!(pool.spent().unwrap().total(), Some(20));
    assert_eq!(d.spent().unwrap().total(), Some(20));
}

/// A pool as a parent run's `PooledCap::capped(cap, ..)` leaves it after a boundary at which the run had spent `own`.
fn pool_after_boundary(cap: u64, own: u64) -> SpendPool {
    let pool = SpendPool::new();
    let mut c = PooledCap::capped(cap, pool.clone());
    let _ = agent_loop::BudgetPolicy::check(
        &mut c,
        &Spent {
            input: Some(own),
            output: None,
            unsplit: None,
        },
    );
    pool
}

#[tokio::test]
async fn a_childs_cap_shrinks_to_what_the_parent_has_left() {
    // The parent's cap is 100 and it had spent 90 at its last boundary: the child may spend 10, whatever its recipe says.
    let (pool, store) = (pool_after_boundary(100, 90), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |_| {
        let mut r = recipe(tool_then("never"), &s);
        r.token_cap = Some(50);
        Some(r)
    });
    let out = run(&mut t, "c1", args("t", "r")).await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("token cap 10"), "{}", out.text);
}

#[tokio::test]
async fn a_recipe_cap_below_what_the_parent_has_left_still_applies() {
    let (pool, store) = (pool_after_boundary(100, 10), Shared::default());
    let s = store.clone();
    let mut t = tool_with(&pool, move |_| {
        let mut r = recipe(tool_then("never"), &s);
        r.token_cap = Some(5);
        Some(r)
    });
    let out = run(&mut t, "c1", args("t", "r")).await;
    assert!(out.text.contains("token cap 5"), "{}", out.text);
}

#[tokio::test]
async fn a_parent_with_nothing_left_declines_the_child_without_starting_it() {
    for own in [100, 120] {
        let (pool, store) = (pool_after_boundary(100, own), Shared::default());
        let built = Arc::new(Mutex::new(0u32));
        let (s, b) = (store.clone(), built.clone());
        let mut t = tool_with(&pool, move |_| {
            *b.lock().unwrap() += 1;
            Some(recipe(answer("x"), &s))
        });
        let out = run(&mut t, "c1", args("t", "r")).await;
        assert!(out.is_error, "{}", out.text);
        assert!(out.text.contains("no tokens left"), "{}", out.text);
        assert_eq!(*built.lock().unwrap(), 0, "no recipe was built");
        assert!(store.load("parent/c1").unwrap().is_none());
        assert_eq!(pool.spent().unwrap(), Spent::default());
    }
}

/// A child that makes `n` tool calls and then answers: `n + 1` model calls of 10 tokens each.
fn long_child(n: usize) -> Mock {
    let mut turns: Vec<Vec<E>> = (0..n)
        .map(|i| {
            vec![
                E::tool_call(format!("t{i}"), "ping", serde_json::json!({})),
                ten(),
            ]
        })
        .collect();
    turns.push(vec![E::text("done"), ten()]);
    Mock(MockCompletionModel::from_stream_turns(turns))
}

#[tokio::test]
async fn the_parents_total_stays_within_its_cap_plus_one_parent_call_plus_one_child_call() {
    // Parent cap 30; the parent makes one model call (10) that starts a child able to spend 60. The child's cap is what the parent
    // has left, so it stops at the first boundary at or over 30; the parent then stops. Bound: total <= cap + one parent call (10)
    // + one child call (10) = 50. Without the shrinking cap the child spends 60 and the total is 70.
    let (pool, store) = (SpendPool::new(), Shared::default());
    let s = store.clone();
    let sub = tool_with(&pool, move |_| Some(recipe(long_child(5), &s)));
    let parent_model = Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("a1", "agent_run", args("t", "r")), ten()],
        vec![E::text("done"), ten()],
    ]));
    let mut d = Driver::new(
        "parent",
        parent_model,
        sub,
        Shared::default(),
        RunConfig::new(),
    );
    d.set_budget(PooledCap::capped(30, pool.clone()), Spent::default());
    let mut run = d.open("go", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    let total = d.spent().unwrap().total().unwrap() + pool.spent().unwrap().total().unwrap();
    assert!(total <= 30 + 10 + 10, "total {total}");
    // The child itself stopped at its (shrunk) cap of 30: three model calls.
    assert_eq!(pool.spent().unwrap().total(), Some(30));
}

#[test]
fn the_roles_text_is_added_to_the_tools_description_and_only_when_given() {
    let pool = SpendPool::new();
    let plain = SubAgentTool::new("p", pool.clone(), |_: &str, _: &str| {
        None::<Recipe<Mock, Ping, Shared>>
    });
    let d = plain.definitions();
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].description,
        "Run a sub-agent on a task and get its answer."
    );
    let with = SubAgentTool::new("p", pool, |_: &str, _: &str| {
        None::<Recipe<Mock, Ping, Shared>>
    })
    .with_roles_text("roles: reviewer (reads code)");
    let d = with.definitions();
    assert_eq!(
        d[0].description,
        "Run a sub-agent on a task and get its answer. roles: reviewer (reads code)"
    );
}
