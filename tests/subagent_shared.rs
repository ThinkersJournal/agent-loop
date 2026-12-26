// SPDX-License-Identifier: MIT OR Apache-2.0
//! `SubAgentTool` runs the `agent_run` calls of one step together (`ToolHost::call_shared`), each child over its own slice of the
//! parent's pool (`docs/SPENDPOOL-SLICES.md`). One tool is the host for both calls, with no wrapper around it.
use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, PooledCap, Recipe, RunConfig, SpendPool, Spent, SubAgentTool, ToolDef, ToolHost,
    ToolOutcome,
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

struct Yielding;
impl ToolHost for Yielding {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            "ping",
            "ping",
            serde_json::json!({"type":"object","properties":{}}),
        )]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        tokio::task::yield_now().await;
        ToolOutcome::ok("pong")
    }
}

fn usage(total: u64) -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(total * 2 / 3);
    u.output_tokens = Some(total - total * 2 / 3);
    E::final_response(u)
}

const CALL: u64 = 30;
const REMAINDER: u64 = 100;

fn child_model() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![
            E::tool_call("p1", "ping", serde_json::json!({})),
            usage(CALL),
        ],
        vec![
            E::tool_call("p2", "ping", serde_json::json!({})),
            usage(CALL),
        ],
        vec![E::text("child done"), usage(CALL)],
    ]))
}

fn parent_model() -> Mock {
    let call = |id: &str| E::tool_call(id, "agent_run", serde_json::json!({"task":"t","role":"r"}));
    Mock(MockCompletionModel::from_stream_turns([
        vec![call("a1"), call("a2"), usage(2)],
        vec![E::text("done"), usage(2)],
    ]))
}

fn interleaved(agents: &[String]) -> bool {
    let mut seen: Vec<&String> = Vec::new();
    for a in agents {
        match seen.iter().position(|s| *s == a) {
            Some(i) if i + 1 != seen.len() => return true,
            Some(_) => {}
            None => seen.push(a),
        }
    }
    false
}

fn child_agents(log: &EventLog) -> Vec<String> {
    log.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Child { agent, .. } => Some(agent),
            _ => None,
        })
        .collect()
}

/// Runs the parent (capped at `REMAINDER`) over one `SubAgentTool`; returns the children's events and the pool.
async fn run_parent(token_cap: Option<u64>) -> (EventLog, EventLog, SpendPool) {
    let children = EventLog::default();
    let sink = children.clone();
    let pool = SpendPool::new();
    let tool = SubAgentTool::new("parent", pool.clone(), move |_: &str, _: &str| {
        let mut r = Recipe::new(child_model(), Yielding, MemoryStore::new(), 8);
        r.events = Some(Box::new(sink.clone()));
        r.token_cap = token_cap;
        Some(r)
    });
    let mut d = Driver::new(
        "parent",
        parent_model(),
        tool,
        MemoryStore::new(),
        RunConfig::new(),
    );
    let parent_log = EventLog::default();
    d.set_sink(parent_log.clone());
    d.set_budget(PooledCap::capped(REMAINDER, pool.clone()), Spent::default());
    let mut run = d.open("go", 8).unwrap();
    let end = d.drive(&mut run).await.unwrap();
    assert!(matches!(end, End::Done(_) | End::Stopped), "{end:?}");
    (children, parent_log, pool)
}

#[tokio::test]
async fn two_sub_agent_calls_in_one_step_are_in_flight_together() {
    let (children, _, _) = run_parent(Some(50)).await;
    let agents = child_agents(&children);
    assert!(agents.iter().any(|a| a == "parent/a1"), "{agents:?}");
    assert!(agents.iter().any(|a| a == "parent/a2"), "{agents:?}");
    assert!(
        interleaved(&agents),
        "the children ran one after the other: {agents:?}"
    );
}

#[tokio::test]
async fn children_in_flight_together_spend_at_most_the_parent_remainder_and_one_call() {
    let (_, _, pool) = run_parent(Some(50)).await;
    let total = pool
        .spent()
        .unwrap()
        .total()
        .expect("the children reported usage");
    assert!(total >= CALL, "a child ran: {total}");
    assert!(
        total <= REMAINDER + CALL,
        "the children spent {total} under a remainder of {REMAINDER}"
    );
}

#[tokio::test]
async fn the_parents_events_stay_in_call_order_whichever_child_finishes_first() {
    let (_, parent, _) = run_parent(Some(50)).await;
    let ids = |started: bool| -> Vec<String> {
        parent
            .events()
            .into_iter()
            .filter_map(|e| match e {
                Event::ToolStarted { id, .. } if started => Some(id),
                Event::ToolFinished { id, .. } if !started => Some(id),
                _ => None,
            })
            .collect()
    };
    assert_eq!(ids(true), ["a1", "a2"]);
    assert_eq!(ids(false), ["a1", "a2"]);
}

#[test]
fn the_detector_flags_events_that_interleave_and_passes_events_that_do_not() {
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert!(interleaved(&v(&["a1", "a2", "a1", "a2"])), "known-bad");
    assert!(interleaved(&v(&["a1", "a2", "a1"])), "known-bad");
    assert!(!interleaved(&v(&["a1", "a1", "a2", "a2"])));
    assert!(!interleaved(&v(&["a1", "a1"])));
    assert!(!interleaved(&[]));
}

#[tokio::test]
async fn a_child_with_no_cap_of_its_own_takes_the_whole_remainder_and_its_sibling_is_declined() {
    let (children, parent, _) = run_parent(None).await;
    let agents = child_agents(&children);
    assert!(agents.iter().any(|a| a == "parent/a1"), "{agents:?}");
    assert!(!agents.iter().any(|a| a == "parent/a2"), "{agents:?}");
    let declined = parent
        .events()
        .into_iter()
        .any(|e| matches!(e, Event::ToolFinished { id, is_error: true } if id == "a2"));
    assert!(declined, "the second call should have been refused");
}

#[test]
fn only_agent_run_is_shared_any_other_name_is_left_to_call() {
    let tool = SubAgentTool::new("parent", SpendPool::new(), |_: &str, _: &str| {
        Some(Recipe::new(child_model(), Yielding, MemoryStore::new(), 8))
    });
    let args = serde_json::json!({"task":"t","role":"r"});
    assert!(tool.call_shared("x", "agent_run", &args).is_some());
    assert!(tool.call_shared("x", "something_else", &args).is_none());
}

#[tokio::test]
async fn the_second_child_is_cut_to_what_the_first_left_even_when_its_recipe_allows_more() {
    // Recipe caps of 80 against a remainder of 100: the slices are 80 and 20. Each child may go over its slice by its last call, so the
    // bound is the remainder plus one call per child; a child that ignored its slice would run to 80 and pass it.
    let (_, _, pool) = run_parent(Some(80)).await;
    let total = pool
        .spent()
        .unwrap()
        .total()
        .expect("the children reported usage");
    assert!(total >= 2 * CALL, "both children ran: {total}");
    assert!(
        total <= REMAINDER + 2 * CALL,
        "the children spent {total} under a remainder of {REMAINDER}"
    );
}
