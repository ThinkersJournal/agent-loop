// SPDX-License-Identifier: MIT OR Apache-2.0
//! Two `agent_run` calls in one step run one after the other: `SubAgentTool` does not implement `ToolHost::call_shared`, because a
//! child's cap is sized from what the parent has left when it starts, and two children started together would each be sized to the
//! same remainder (`docs/CONCURRENT-CALLS.md`). The children's tool yields once, so children that were in flight together would
//! interleave their events in the parent's stream.
use std::sync::Arc;

use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, Recipe, RunConfig, SpendPool, SubAgentTool, ToolDef, ToolHost, ToolOutcome,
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

/// A tool that gives the runtime a turn before it answers.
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

fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

fn child_model() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("p1", "ping", serde_json::json!({})), ten()],
        vec![E::text("child done"), ten()],
    ]))
}

/// The children's session ids, in the order their events arrive; true when one id appears again after another began.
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
async fn two_sub_agent_calls_in_one_step_run_one_after_the_other() {
    // A child's events, wrapped with its session id, go to its recipe's sink: both recipes share one log.
    let children = EventLog::default();
    let sink = children.clone();
    let sub = SubAgentTool::new("parent", SpendPool::new(), move |_: &str, _: &str| {
        let mut r = Recipe::new(child_model(), Yielding, MemoryStore::new(), 6);
        r.events = Some(Box::new(sink.clone()));
        Some(r)
    });
    let model = Mock(MockCompletionModel::from_stream_turns([
        vec![
            E::tool_call(
                "a1",
                "agent_run",
                serde_json::json!({"task":"t","role":"r"}),
            ),
            E::tool_call(
                "a2",
                "agent_run",
                serde_json::json!({"task":"t","role":"r"}),
            ),
            ten(),
        ],
        vec![E::text("done"), ten()],
    ]));
    let log = EventLog::default();
    let mut d = Driver::new("parent", model, sub, MemoryStore::new(), RunConfig::new());
    d.set_sink(log.clone());
    let mut run = d.open("go", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    let agents = child_agents(&children);
    // The control: both children ran and each emitted several events, so an overlap would have shown.
    assert!(agents.iter().any(|a| a == "parent/a1"), "{agents:?}");
    assert!(agents.iter().any(|a| a == "parent/a2"), "{agents:?}");
    assert!(agents.len() >= 8, "{agents:?}");
    assert!(!interleaved(&agents), "{agents:?}");
}

/// The known-bad: the same two calls with the two children made concurrent from outside (a `call_shared` over two `SubAgentTool`s,
/// one per call id, each behind its own lock). The detector must flag its events: if it did not, the test above would prove nothing.
struct Fan<H> {
    slots: Vec<Arc<tokio::sync::Mutex<H>>>,
}
impl<H: ToolHost> ToolHost for Fan<H> {
    fn definitions(&self) -> Vec<ToolDef> {
        self.slots[0].try_lock().unwrap().definitions()
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("the in-order path must not be used")
    }
    fn call_shared(
        &self,
        id: &str,
        name: &str,
        args: &serde_json::Value,
    ) -> Option<impl Future<Output = ToolOutcome>> {
        let slot = self.slots[usize::from(id != "a1")].clone();
        let (id, name, args) = (id.to_string(), name.to_string(), args.clone());
        Some(async move { slot.lock().await.call(&id, &name, &args).await })
    }
}

fn one_child_tool(children: &EventLog) -> impl ToolHost + use<> {
    let sink = children.clone();
    SubAgentTool::new("parent", SpendPool::new(), move |_: &str, _: &str| {
        let mut r = Recipe::new(child_model(), Yielding, MemoryStore::new(), 6);
        r.events = Some(Box::new(sink.clone()));
        Some(r)
    })
}

#[tokio::test]
async fn the_same_two_calls_made_concurrent_do_interleave_and_the_detector_sees_it() {
    let children = EventLog::default();
    let fan = Fan {
        slots: vec![
            Arc::new(tokio::sync::Mutex::new(one_child_tool(&children))),
            Arc::new(tokio::sync::Mutex::new(one_child_tool(&children))),
        ],
    };
    let model = Mock(MockCompletionModel::from_stream_turns([
        vec![
            E::tool_call(
                "a1",
                "agent_run",
                serde_json::json!({"task":"t","role":"r"}),
            ),
            E::tool_call(
                "a2",
                "agent_run",
                serde_json::json!({"task":"t","role":"r"}),
            ),
            ten(),
        ],
        vec![E::text("done"), ten()],
    ]));
    let mut d = Driver::new("parent", model, fan, MemoryStore::new(), RunConfig::new());
    let mut run = d.open("go", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    let agents = child_agents(&children);
    assert!(agents.len() >= 8, "{agents:?}");
    assert!(interleaved(&agents), "{agents:?}");
}
