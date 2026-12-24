// SPDX-License-Identifier: MIT OR Apache-2.0
//! `SpendPool` and `PooledCap`: what a tool inside a run spent (a sub-agent's tokens) counts toward the run's own cap. Against a mock
//! model, not a provider.

use agent_loop::{
    BudgetDecision, BudgetPolicy, Capabilities, Driver, End, Event, EventLog, MemoryStore, Model,
    ModelError, ModelRequest, ModelStream, PooledCap, SpendPool, Spent, TokenCap, ToolDef,
    ToolHost, ToolOutcome,
};
use rig_core::completion::Usage;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

fn spent(total: u64) -> Spent {
    Spent {
        input: Some(total),
        output: None,
        unsplit: None,
    }
}

#[test]
fn an_empty_pool_is_unknown_not_zero_and_adds_sum_each_counter() {
    let pool = SpendPool::new();
    assert_eq!(pool.spent().unwrap(), Spent::default());
    pool.add(&spent(10)).unwrap();
    pool.add(&Spent {
        input: Some(5),
        output: Some(3),
        unsplit: None,
    })
    .unwrap();
    assert_eq!(
        pool.spent().unwrap(),
        Spent {
            input: Some(15),
            output: Some(3),
            unsplit: None
        }
    );
    assert_eq!(pool.spent().unwrap().total(), Some(18));
}

#[test]
fn a_clone_shares_the_pool() {
    let a = SpendPool::new();
    let b = a.clone();
    b.add(&spent(7)).unwrap();
    assert_eq!(a.spent().unwrap().total(), Some(7));
}

#[test]
fn the_pool_counts_toward_the_cap_at_the_boundary() {
    let pool = SpendPool::new();
    pool.add(&spent(40)).unwrap();
    let mut p = PooledCap::new(TokenCap::new(100), pool.clone());
    // 60 of the run's own + 40 pooled = 100: stop. One pooled token fewer: go on.
    assert!(matches!(p.check(&spent(60)), BudgetDecision::Stop(_)));
    assert_eq!(p.check(&spent(59)), BudgetDecision::Continue);
    // The control: the same own spend with an empty pool does not stop.
    let mut alone = PooledCap::new(TokenCap::new(100), SpendPool::new());
    assert_eq!(alone.check(&spent(60)), BudgetDecision::Continue);
}

#[test]
fn a_run_that_reported_nothing_still_sees_the_pool() {
    let pool = SpendPool::new();
    pool.add(&spent(100)).unwrap();
    let mut p = PooledCap::new(TokenCap::new(100), pool);
    assert!(matches!(
        p.check(&Spent::default()),
        BudgetDecision::Stop(_)
    ));
}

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

/// A tool that spends `per_call` tokens into a pool each time it runs, as a sub-agent's tool would.
struct Spender {
    pool: SpendPool,
    per_call: u64,
}
impl ToolHost for Spender {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            "ping",
            "ping",
            serde_json::json!({"type":"object","properties":{}}),
        )]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        self.pool.add(&spent(self.per_call)).unwrap();
        ToolOutcome::ok("pong")
    }
}

/// 6 in, 4 out: 10 per call.
fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

fn three_calls() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "ping", serde_json::json!({})), ten()],
        vec![E::tool_call("t2", "ping", serde_json::json!({})), ten()],
        vec![E::text("done"), ten()],
    ]))
}

async fn model_calls_with(per_call: u64) -> (End, usize) {
    let pool = SpendPool::new();
    let log = EventLog::default();
    let mut d = Driver::new(
        "s",
        three_calls(),
        Spender {
            pool: pool.clone(),
            per_call,
        },
        MemoryStore::new(),
        agent_loop::RunConfig::new(),
    );
    d.set_sink(log.clone());
    d.set_budget(PooledCap::new(TokenCap::new(25), pool), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    let end = d.drive(&mut run).await.unwrap();
    let calls = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::ModelCall { .. }))
        .count();
    (end, calls)
}

#[tokio::test]
async fn what_a_tool_spent_during_the_run_stops_the_parent_at_the_next_boundary() {
    // Each model call is 10 and the tool adds 10: after call 1 the total is 20, after call 2 it is 40 (cap 25), so call 3 never happens.
    let (end, calls) = model_calls_with(10).await;
    assert_eq!(end, End::Stopped);
    assert_eq!(calls, 2);
}

#[tokio::test]
async fn the_control_with_a_tool_that_spends_nothing_runs_to_the_end() {
    // Own spend only: 10, then 20, then the third call is made (cap 25): the run finishes.
    let (end, calls) = model_calls_with(0).await;
    assert_eq!(end, End::Done("done".into()));
    assert_eq!(calls, 3);
}

/// A policy that records the total it was asked about, and never stops.
struct Seen(std::sync::Arc<std::sync::Mutex<Vec<Option<u64>>>>);
impl BudgetPolicy for Seen {
    fn check(&mut self, spent: &Spent) -> BudgetDecision {
        self.0.lock().unwrap().push(spent.total());
        BudgetDecision::Continue
    }
}

#[tokio::test]
async fn a_tools_spend_is_counted_once_and_the_runs_own_spend_is_not_pooled() {
    // Three model calls of 10 each; the tool runs twice and adds 7 each time.
    let pool = SpendPool::new();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let mut d = Driver::new(
        "s",
        three_calls(),
        Spender {
            pool: pool.clone(),
            per_call: 7,
        },
        MemoryStore::new(),
        agent_loop::RunConfig::new(),
    );
    d.set_budget(
        PooledCap::new(Seen(seen.clone()), pool.clone()),
        Spent::default(),
    );
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    // At each boundary the policy saw own + pool: nothing yet, 10 + 7, 20 + 14.
    assert_eq!(*seen.lock().unwrap(), [None, Some(17), Some(34)]);
    // The pool holds what the tool added (2 x 7) and none of the run's own 30; the run's own total is kept apart.
    assert_eq!(pool.spent().unwrap().total(), Some(14));
    assert_eq!(d.spent().unwrap().total(), Some(30));
}

#[test]
fn a_sub_agent_of_a_sub_agent_has_a_pool_of_its_own_and_its_total_reaches_the_parent_once() {
    let root = SpendPool::new();
    let child = SpendPool::new();
    // A grandchild spent 5 (added to the child's pool); the child's own model calls spent 10.
    child.add(&spent(5)).unwrap();
    let child_total = child.combined(&spent(10)).unwrap();
    assert_eq!(child_total.total(), Some(15));
    // When the child ends its total goes into the parent's pool once: 15, not 20 (the grandchild's 5 is not added a second time).
    root.add(&child_total).unwrap();
    assert_eq!(root.spent().unwrap().total(), Some(15));
    // The child's cap counts the child and its own sub-agents, not what its siblings spent in the parent's pool.
    root.add(&spent(100)).unwrap();
    let mut cap = PooledCap::new(TokenCap::new(16), child.clone());
    assert_eq!(cap.check(&spent(10)), BudgetDecision::Continue); // 10 + 5 = 15 < 16
    assert!(matches!(cap.check(&spent(11)), BudgetDecision::Stop(_))); // 11 + 5 = 16
}

#[test]
fn the_file_that_holds_the_pools_lock_has_no_await_so_it_is_never_held_across_one() {
    // The scan finds every file in `src/` with a line that puts a `Mutex<` around `Spent` or `PoolState`, wherever the pool is moved or
    // renamed, and requires that none of them has `async ` or `.await` outside a `//` comment line and that each denies
    // `clippy::await_holding_lock`. The control: at least one file is found.
    let mut found = vec![];
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap();
        let code: String = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        // A lock around the pool's state or a `Spent`, written in any path form (`Mutex<crate::Spent>` included).
        let locks_the_pool = code
            .lines()
            .any(|l| l.contains("Mutex<") && (l.contains("Spent") || l.contains("PoolState")));
        if !locks_the_pool {
            continue;
        }
        assert!(!code.contains(".await"), "an await in {path:?}");
        assert!(!code.contains("async "), "an async fn in {path:?}");
        assert!(
            code.contains("await_holding_lock"),
            "{path:?} lacks the deny"
        );
        found.push(path);
    }
    assert!(!found.is_empty(), "no file locks the pool's state");
}

#[test]
fn a_pool_that_knows_the_cap_says_what_is_left_and_never_goes_below_zero() {
    let pool = SpendPool::new();
    assert_eq!(
        pool.remaining().unwrap(),
        None,
        "no cap known: nothing to say"
    );
    let mut cap = PooledCap::capped(100, pool.clone());
    assert_eq!(pool.remaining().unwrap(), Some(100));
    // The run's own spend, as the cap saw it at the last boundary, and what its tools added, both come off.
    let _ = cap.check(&spent(30));
    assert_eq!(pool.remaining().unwrap(), Some(70));
    pool.add(&spent(20)).unwrap();
    assert_eq!(pool.remaining().unwrap(), Some(50));
    // Over the cap: zero, not a wrapped number.
    let _ = cap.check(&spent(150));
    assert_eq!(pool.remaining().unwrap(), Some(0));
}

#[test]
fn a_cap_the_pool_was_not_told_leaves_remaining_unknown_even_after_a_check() {
    let pool = SpendPool::new();
    let mut cap = PooledCap::new(TokenCap::new(100), pool.clone());
    let _ = cap.check(&spent(30));
    assert_eq!(pool.remaining().unwrap(), None);
}

#[test]
fn a_capped_pool_stops_at_the_cap_like_a_token_cap_over_the_combined_spend() {
    let pool = SpendPool::new();
    pool.add(&spent(40)).unwrap();
    let mut cap = PooledCap::capped(100, pool);
    assert!(matches!(cap.check(&spent(60)), BudgetDecision::Stop(_)));
    assert_eq!(cap.check(&spent(59)), BudgetDecision::Continue);
}
