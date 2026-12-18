// SPDX-License-Identifier: MIT OR Apache-2.0
//! A first run: a `Driver` over a scripted model and one tool, with a token cap.
//!
//! `cargo run --example quickstart`. The model is rig-core's test mock, so nothing leaves the machine. To use a real model,
//! implement `Model` over a rig provider the same way: `ModelStream::from_rig(provider_model.stream(request.into_rig())?)`.

use agent_loop::{
    Capabilities, Driver, End, EventLog, MemoryStore, Model, ModelError, ModelRequest, ModelStream,
    RunConfig, Spent, TokenCap, ToolDef, ToolHost, ToolOutcome,
};
use rig_core::completion::Usage;
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

struct Scripted(MockCompletionModel);
impl Model for Scripted {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    async fn stream(&self, r: ModelRequest) -> Result<ModelStream, ModelError> {
        Ok(ModelStream::from_rig(self.0.stream(r.into_rig())?))
    }
}

struct Clock;
impl ToolHost for Clock {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            "now",
            "What time is it?",
            serde_json::json!({"type":"object","properties":{}}),
        )]
    }
    async fn call(&mut self, _id: &str, _name: &str, _args: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::ok("12:00")
    }
}

/// A reply that reports its tokens. A provider that reports only a total is counted by its total; one that reports nothing
/// stops a capped run (`StopReason::UsageUnreported`) unless the host calls `Driver::allow_unreported_usage`.
fn used(input: u64, output: u64) -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(input);
    u.output_tokens = Some(output);
    E::final_response(u)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let model = Scripted(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "now", serde_json::json!({})), used(6, 4)],
        vec![E::text("It is 12:00."), used(6, 4)],
    ]));
    let mut driver = Driver::new(
        "quickstart",
        model,
        Clock,
        MemoryStore::new(),
        RunConfig::new().max_turns(4),
    );
    let log = EventLog::default();
    driver.set_sink(log.clone());
    // Stop (resumably) once 1000 tokens are spent; nothing carried in from an earlier drive.
    driver.set_budget(TokenCap::new(1000), Spent::default());

    let mut run = driver.open("What time is it?", 4).expect("open");
    match driver.drive(&mut run).await.expect("drive") {
        End::Done(answer) => println!("{answer}"),
        End::Stopped => println!("stopped; the run is saved and can be resumed"),
    }
    for event in log.events() {
        println!("{event:?}");
    }
}
