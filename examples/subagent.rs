// SPDX-License-Identifier: MIT OR Apache-2.0
//! A parent run that starts a sub-agent: `SubAgentTool`, a `SpendPool`, a cap that counts the child's spend, and the child's events in the
//! parent's log.
//!
//! `cargo run --example subagent`. Both models are rig-core's test mock, so nothing leaves the machine.

use agent_loop::{
    Capabilities, Driver, End, Event, EventLog, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, PooledCap, Recipe, RunConfig, SpendPool, Spent, SubAgentTool, ToolDef, ToolHost,
    ToolOutcome,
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

/// The child has no tools of its own; a `ToolHost` with no definitions is enough.
struct NoTools;
impl ToolHost for NoTools {
    fn definitions(&self) -> Vec<ToolDef> {
        Vec::new()
    }
    async fn call(&mut self, _id: &str, name: &str, _args: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error(format!("no tool {name}"))
    }
}

/// A reply that reports 6 input and 4 output tokens.
fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    // One pool, shared by the tool (which adds each child's spend) and the parent's cap (which reads it).
    let pool = SpendPool::new();
    // Where the child's events go: a clone of the log the parent's driver writes to.
    let log = EventLog::new();

    // The function the tool calls with the model's role and the child's session id (`<parent session>/<call id>`). `None` is an unknown role.
    let child_log = log.clone();
    let tool = SubAgentTool::new(
        "parent",
        pool.clone(),
        move |role: &str, _child_session: &str| {
            (role == "researcher").then(|| {
                let model = Scripted(MockCompletionModel::from_stream_turns([vec![
                    E::text("the child's answer"),
                    ten(),
                ]]));
                // `Recipe::new(model, tools, store, max_turns)`; the rest are public fields.
                let mut recipe = Recipe::new(model, NoTools, MemoryStore::new(), 4);
                recipe.token_cap = Some(50); // the child stops at 50 tokens, or at what the parent has left if that is less
                recipe.events = Some(Box::new(child_log.clone())); // its events reach `log` as `Event::Child`
                recipe
            })
        },
    )
    // A sub-agent's own `agent_run` is refused with the default depth of 1; `.with_max_depth(2)` would allow one more level.
    .with_roles_text("roles: researcher (looks things up)");

    let parent_model = Scripted(MockCompletionModel::from_stream_turns([
        vec![
            E::tool_call(
                "call-1",
                "agent_run",
                serde_json::json!({"task": "find it", "role": "researcher"}),
            ),
            ten(),
        ],
        vec![E::text("done"), ten()],
    ]));
    let mut driver = Driver::new(
        "parent",
        parent_model,
        tool,
        MemoryStore::new(),
        RunConfig::new(),
    );
    driver.set_sink(log.clone());
    // The parent's cap of 200 counts its own calls plus what its children spent, through the same pool.
    driver.set_budget(PooledCap::capped(200, pool.clone()), Spent::default());

    let mut run = driver.open("find it and report", 6).expect("open");
    match driver.drive(&mut run).await.expect("drive") {
        End::Done(text) => println!("parent answered: {text}"),
        End::Stopped => println!("parent stopped"),
    }
    for e in log.events() {
        if let Event::Child { agent, event } = e {
            println!("child {agent}: {event:?}");
        }
    }
    println!(
        "children spent {:?} tokens",
        pool.spent().expect("pool").total()
    );
}
