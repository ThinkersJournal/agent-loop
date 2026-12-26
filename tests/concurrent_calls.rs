// SPDX-License-Identifier: MIT OR Apache-2.0
//! Concurrent tool calls in one step (`docs/CONCURRENT-CALLS.md`): a host that offers `ToolHost::call_shared` for every call of a
//! step has them run together; hooks, events and the recorded answers stay in call order; any other host runs in order as before.
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, Hook, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, RunConfig, ToolCall, ToolDecision, ToolDef, ToolHost, ToolOutcome,
};
use futures::channel::oneshot;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

struct Mock(MockCompletionModel);
impl Model for Mock {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    async fn stream(&self, r: ModelRequest) -> Result<ModelStream, ModelError> {
        Ok(ModelStream::from_rig(self.0.stream(r.into_rig())?))
    }
}

/// One step with two tool calls, then the answer.
fn two_calls() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![
            E::tool_call("t1", "work", serde_json::json!({})),
            E::tool_call("t2", "work", serde_json::json!({})),
            E::final_response_with_total_tokens(1),
        ],
        vec![E::text("done"), E::final_response_with_total_tokens(1)],
    ]))
}

fn defs() -> Vec<ToolDef> {
    vec![ToolDef::new(
        "work",
        "work",
        serde_json::json!({"type":"object","properties":{}}),
    )]
}

/// `t1` cannot finish until `t2` has finished, so the two calls only complete if they are in flight together.
struct Together {
    rx: Arc<Mutex<Option<oneshot::Receiver<()>>>>,
    tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    finished: Arc<Mutex<Vec<String>>>,
}
impl Together {
    fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
        let (tx, rx) = oneshot::channel();
        let finished = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                rx: Arc::new(Mutex::new(Some(rx))),
                tx: Arc::new(Mutex::new(Some(tx))),
                finished: finished.clone(),
            },
            finished,
        )
    }
}
impl ToolHost for Together {
    fn definitions(&self) -> Vec<ToolDef> {
        defs()
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("the in-order path must not be used")
    }
    fn call_shared(
        &self,
        id: &str,
        _: &str,
        _: &serde_json::Value,
    ) -> Option<impl Future<Output = ToolOutcome>> {
        // Nothing is taken until the future is polled: the driver builds one first as a probe and drops it.
        let id = id.to_string();
        let (rx, tx) = (self.rx.clone(), self.tx.clone());
        let finished = self.finished.clone();
        Some(async move {
            if id == "t1" {
                let rx = rx.lock().unwrap().take().unwrap();
                rx.await.unwrap();
            }
            if id == "t2" {
                tx.lock().unwrap().take().unwrap().send(()).unwrap();
            }
            finished.lock().unwrap().push(id.clone());
            ToolOutcome::ok(format!("done {id}"))
        })
    }
}

fn finished_ids(log: &EventLog) -> Vec<String> {
    log.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::ToolFinished { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn two_calls_in_one_step_overlap() {
    let (tools, finished) = Together::new();
    let mut d = Driver::new(
        "s",
        two_calls(),
        tools,
        MemoryStore::new(),
        RunConfig::new(),
    );
    let mut run = d.open("go", 5).unwrap();
    let end = tokio::time::timeout(Duration::from_secs(5), d.drive(&mut run))
        .await
        .expect("t1 waits for t2: run in order, this never ends")
        .unwrap();
    assert_eq!(end, End::Done("done".into()));
    assert_eq!(*finished.lock().unwrap(), ["t2", "t1"], "t2 finished first");
}

/// Records which outcome `after_tool` is shown for which call.
struct Seen(Arc<Mutex<Vec<(String, String)>>>);
impl Hook for Seen {
    fn after_tool(&mut self, call: ToolCall<'_>, outcome: &ToolOutcome) -> Option<ToolOutcome> {
        self.0
            .lock()
            .unwrap()
            .push((call.id.to_string(), outcome.text.clone()));
        None
    }
}

#[tokio::test]
async fn answers_and_events_are_in_call_order_whichever_finishes_first() {
    let (tools, _) = Together::new();
    let log = EventLog::new();
    let mut d = Driver::new(
        "s",
        two_calls(),
        tools,
        MemoryStore::new(),
        RunConfig::new(),
    );
    d.set_sink(log.clone());
    let seen = Arc::new(Mutex::new(Vec::new()));
    d.set_hook(Seen(seen.clone()));
    let mut run = d.open("go", 5).unwrap();
    tokio::time::timeout(Duration::from_secs(5), d.drive(&mut run))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(finished_ids(&log), ["t1", "t2"]);
    let pairs = [("t1", "done t1"), ("t2", "done t2")].map(|(a, b)| (a.to_string(), b.to_string()));
    assert_eq!(
        *seen.lock().unwrap(),
        pairs,
        "each call is shown its own outcome, in call order"
    );
    let started: Vec<String> = log
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::ToolStarted { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(started, ["t1", "t2"]);
}

struct DenyFirst;
impl Hook for DenyFirst {
    fn before_tool(&mut self, call: ToolCall<'_>) -> ToolDecision {
        if call.id == "t1" {
            ToolDecision::Deny("no".into())
        } else {
            ToolDecision::Allow
        }
    }
}

/// Host whose shared futures just answer; counts what ran.
struct Counting(Arc<Mutex<Vec<String>>>);
impl ToolHost for Counting {
    fn definitions(&self) -> Vec<ToolDef> {
        defs()
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("the in-order path must not be used")
    }
    fn call_shared(
        &self,
        id: &str,
        _: &str,
        _: &serde_json::Value,
    ) -> Option<impl Future<Output = ToolOutcome>> {
        let (id, ran) = (id.to_string(), self.0.clone());
        Some(async move {
            ran.lock().unwrap().push(id);
            ToolOutcome::ok("ran")
        })
    }
}

#[tokio::test]
async fn a_hook_deny_on_one_call_does_not_stop_the_other() {
    let ran = Arc::new(Mutex::new(Vec::new()));
    let mut d = Driver::new(
        "s",
        two_calls(),
        Counting(ran.clone()),
        MemoryStore::new(),
        RunConfig::new(),
    );
    d.set_hook(DenyFirst);
    let mut run = d.open("go", 5).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    assert_eq!(
        *ran.lock().unwrap(),
        ["t2"],
        "t1 was denied and never ran; t2 ran"
    );
}

/// A host with no `call_shared`: calls run one at a time, in order, as before.
struct InOrder {
    in_flight: usize,
    max: Arc<Mutex<usize>>,
    order: Arc<Mutex<Vec<String>>>,
}
impl ToolHost for InOrder {
    fn definitions(&self) -> Vec<ToolDef> {
        defs()
    }
    async fn call(&mut self, id: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        self.in_flight += 1;
        {
            let mut m = self.max.lock().unwrap();
            *m = (*m).max(self.in_flight);
        }
        tokio::task::yield_now().await;
        self.order.lock().unwrap().push(id.to_string());
        self.in_flight -= 1;
        ToolOutcome::ok("ok")
    }
}

#[tokio::test]
async fn a_host_without_call_shared_runs_in_order_one_at_a_time() {
    let (max, order) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(Vec::new())));
    let tools = InOrder {
        in_flight: 0,
        max: max.clone(),
        order: order.clone(),
    };
    let mut d = Driver::new(
        "s",
        two_calls(),
        tools,
        MemoryStore::new(),
        RunConfig::new(),
    );
    let mut run = d.open("go", 5).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    assert_eq!(*max.lock().unwrap(), 1);
    assert_eq!(*order.lock().unwrap(), ["t1", "t2"]);
}
