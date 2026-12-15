// SPDX-License-Identifier: MIT OR Apache-2.0
//! Our `ToolDef` reaches the model's request unchanged, and a nameless one stops the drive before the model is called.

use std::sync::{Arc, Mutex};

use agent_loop::{
    Capabilities, Driver, DriverError, MemoryStore, Model, RunConfig, ToolDef, ToolHost,
    ToolOutcome,
};
use rig_core::completion::CompletionRequest;
use rig_core::error::ProviderError;
use rig_core::streaming::CompletionStream;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

struct Spy {
    inner: MockCompletionModel,
    seen: Arc<Mutex<Vec<CompletionRequest>>>,
}

impl Model for Spy {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    async fn stream(&self, r: CompletionRequest) -> Result<CompletionStream, ProviderError> {
        self.seen.lock().unwrap().push(r.clone());
        self.inner.stream(r)
    }
}

struct One(&'static str);

impl ToolHost for One {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            self.0,
            "what it does",
            serde_json::json!({"type":"object","properties":{"x":{"type":"number"}}}),
        )]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("not called")
    }
}

type Seen = Arc<Mutex<Vec<CompletionRequest>>>;

async fn drive(name: &'static str) -> (Result<(), DriverError>, Seen) {
    let seen = Seen::default();
    let model = Spy {
        inner: MockCompletionModel::from_stream_turns([vec![
            E::text("ok"),
            E::final_response_with_total_tokens(1),
        ]]),
        seen: seen.clone(),
    };
    let mut d = Driver::new(
        "s",
        model,
        One(name),
        MemoryStore::default(),
        RunConfig::new().max_turns(1),
    );
    let mut run = d.open("go", 1).unwrap();
    let out = d.drive(&mut run).await.map(|_| ());
    (out, seen)
}

#[tokio::test]
async fn a_definition_reaches_the_request_field_for_field() {
    let (out, seen) = drive("add").await;
    out.unwrap();
    let seen = seen.lock().unwrap();
    let got = &seen[0].tools;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].name.as_str(), "add");
    assert_eq!(got[0].description, "what it does");
    assert_eq!(got[0].parameters, One("add").definitions()[0].parameters);
}

#[tokio::test]
async fn an_empty_name_stops_the_drive_before_the_model_is_called() {
    let (out, seen) = drive("").await;
    let e = out.unwrap_err().to_string();
    assert!(e.starts_with("tool definition: "), "{e}");
    assert!(seen.lock().unwrap().is_empty());
}
