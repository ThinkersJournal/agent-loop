// SPDX-License-Identifier: MIT OR Apache-2.0
//! `Event::Child`: a sub-agent's events reach the parent's event stream, wrapped with the sub-agent's session id.

use std::sync::{Arc, Mutex};

use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, Recipe, RunConfig, SessionStore, SpendPool, Status, StoreError, SubAgentTool,
    ToolDef, ToolHost, ToolOutcome,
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

fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

fn answer(text: &str) -> Mock {
    Mock(MockCompletionModel::from_stream_turns([vec![
        E::text(text),
        ten(),
    ]]))
}

fn args() -> serde_json::Value {
    serde_json::json!({"task": "t", "role": "r"})
}

/// A parent that calls `agent_run` once and then answers; the child's recipe sends its events to `child_sink` when given.
async fn run_parent(child_sink: Option<EventLog>) -> (EventLog, End) {
    let store = Shared::default();
    let s = store.clone();
    let sub = SubAgentTool::new("parent", SpendPool::new(), move |_: &str, _: &str| {
        let mut r = Recipe::new(answer("child says hi"), Ping, s.clone(), 4);
        if let Some(sink) = child_sink.clone() {
            r.events = Some(Box::new(sink));
        }
        Some(r)
    });
    let model = Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("a1", "agent_run", args()), ten()],
        vec![E::text("done"), ten()],
    ]));
    let log = EventLog::default();
    let mut d = Driver::new("parent", model, sub, Shared::default(), RunConfig::new());
    d.set_sink(log.clone());
    let mut run = d.open("go", 8).unwrap();
    let end = d.drive(&mut run).await.unwrap();
    (log, end)
}

fn children(log: &EventLog) -> Vec<(String, Event)> {
    log.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Child { agent, event } => Some((agent, *event)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_childs_events_reach_the_sink_wrapped_with_its_session_id() {
    let shared = EventLog::default();
    let (_parent, end) = run_parent(Some(shared.clone())).await;
    assert_eq!(end, End::Done("done".into()));
    let got = children(&shared);
    assert!(!got.is_empty(), "the child emitted nothing");
    assert!(got.iter().all(|(a, _)| a == "parent/a1"), "{got:?}");
    let kinds: Vec<_> = got.iter().map(|(_, e)| e.clone()).collect();
    assert!(matches!(
        kinds.first(),
        Some(Event::Started { resumed: false })
    ));
    assert!(kinds.contains(&Event::Finished));
    assert!(
        kinds
            .iter()
            .any(|e| matches!(e, Event::ModelCall { turn: 1 }))
    );
}

#[tokio::test]
async fn with_no_sink_on_the_recipe_the_parents_stream_has_no_child_events() {
    let (parent, end) = run_parent(None).await;
    assert_eq!(end, End::Done("done".into()));
    assert!(children(&parent).is_empty());
    assert!(
        parent
            .events()
            .iter()
            .any(|e| matches!(e, Event::ToolFinished { .. })),
        "control: the parent's own events are there"
    );
}

#[tokio::test]
async fn a_childs_events_sit_between_the_parents_tool_started_and_tool_finished() {
    // One log serves as the parent's sink and as the child's, so their order is the order they happened in.
    let store = Shared::default();
    let log = EventLog::default();
    let (s, l) = (store.clone(), log.clone());
    let sub = SubAgentTool::new("parent", SpendPool::new(), move |_: &str, _: &str| {
        let mut r = Recipe::new(answer("c"), Ping, s.clone(), 4);
        r.events = Some(Box::new(l.clone()));
        Some(r)
    });
    let model = Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("a1", "agent_run", args()), ten()],
        vec![E::text("done"), ten()],
    ]));
    let mut d = Driver::new("parent", model, sub, Shared::default(), RunConfig::new());
    d.set_sink(log.clone());
    let mut run = d.open("go", 8).unwrap();
    d.drive(&mut run).await.unwrap();
    let ev = log.events();
    let started = ev
        .iter()
        .position(|e| matches!(e, Event::ToolStarted { .. }))
        .unwrap();
    let finished = ev
        .iter()
        .position(|e| matches!(e, Event::ToolFinished { .. }))
        .unwrap();
    let child_at: Vec<_> = ev
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, Event::Child { .. }))
        .map(|(i, _)| i)
        .collect();
    assert!(!child_at.is_empty());
    assert!(
        child_at.iter().all(|i| *i > started && *i < finished),
        "{child_at:?} not inside {started}..{finished}"
    );
}

#[test]
fn a_childs_events_do_not_change_the_parents_status() {
    let own = [
        Event::Started { resumed: false },
        Event::ModelCall { turn: 1 },
        Event::Usage {
            input: Some(6),
            output: Some(4),
        },
    ];
    let before = Status::from_events(own.iter());
    let mut all = own.to_vec();
    all.push(Event::Child {
        agent: "p/c".into(),
        event: Box::new(Event::Usage {
            input: Some(600),
            output: Some(400),
        }),
    });
    all.push(Event::Child {
        agent: "p/c".into(),
        event: Box::new(Event::Error {
            message: "x".into(),
        }),
    });
    assert_eq!(Status::from_events(all.iter()), before);
}

#[tokio::test]
async fn a_second_child_is_told_apart_by_its_session_id() {
    let store = Shared::default();
    let log = EventLog::default();
    let (s, l) = (store.clone(), log.clone());
    let mut t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        let mut r = Recipe::new(answer("c"), Ping, s.clone(), 4);
        r.events = Some(Box::new(l.clone()));
        Some(r)
    });
    t.call("c1", "agent_run", &args()).await;
    t.call("c2", "agent_run", &args()).await;
    let ids: std::collections::BTreeSet<_> = children(&log).into_iter().map(|(a, _)| a).collect();
    assert_eq!(
        ids.into_iter().collect::<Vec<_>>(),
        ["p/c1".to_string(), "p/c2".to_string()]
    );
}
