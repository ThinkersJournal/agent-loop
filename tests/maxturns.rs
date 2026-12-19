// SPDX-License-Identifier: MIT OR Apache-2.0
//! Two places set a turn limit: `RunConfig::max_turns` and the `max_turns` argument of `Driver::open`. Which one limits a run?

use agent_loop::{
    Capabilities, Driver, DriverError, End, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, RunConfig, ToolDef, ToolHost, ToolOutcome,
};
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

struct Step;
impl ToolHost for Step {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![ToolDef::new(
            "step",
            "step",
            serde_json::json!({"type":"object","properties":{}}),
        )]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::ok("ok".to_string())
    }
}

/// Two tool calls, then the answer: three model calls.
fn three_calls() -> Mock {
    let tool = |id: &str| {
        vec![
            E::tool_call(id, "step", serde_json::json!({})),
            E::final_response_with_total_tokens(1),
        ]
    };
    Mock(MockCompletionModel::from_stream_turns([
        tool("c1"),
        tool("c2"),
        vec![E::text("done"), E::final_response_with_total_tokens(1)],
    ]))
}

async fn drive(config_turns: usize, open_turns: usize) -> Result<End, DriverError> {
    let mut d = Driver::new(
        "s",
        three_calls(),
        Step,
        MemoryStore::new(),
        RunConfig::new().max_turns(config_turns),
    );
    let mut r = d.open("go", open_turns).unwrap();
    d.drive(&mut r).await
}

#[tokio::test]
async fn the_open_argument_is_the_limit_not_the_run_config() {
    // The run needs three model calls. A generous open argument lets it finish whatever the config says.
    assert_eq!(drive(1, 3).await.unwrap(), End::Done("done".into()));
    // A short open argument stops it even though the config would allow more.
    assert!(drive(8, 1).await.is_err());
    assert!(drive(8, 2).await.is_err());
}
