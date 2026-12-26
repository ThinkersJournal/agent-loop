// SPDX-License-Identifier: MIT OR Apache-2.0
//! Children that run together must not between them spend more than the parent has left (`docs/SPENDPOOL-SLICES.md`).
//!
//! A cap is checked before each model call, so a child may go over its own cap by its last call (the README says so). The bound
//! asserted here is therefore the parent's remainder plus one call. Run in order, two children stay within it. Run together on the
//! current code, each is sized to the same remainder and each makes all its calls, so together they pass it.
//!
//! `SubAgentTool` does not implement `call_shared`, so this file forces the concurrency from outside: a `call_shared` over two
//! `SubAgentTool`s that share one pool, one per call id, each behind its own lock.
use std::sync::Arc;

use agent_loop::{
    Capabilities, Driver, End, MemoryStore, Model, ModelError, ModelRequest, ModelStream,
    PooledCap, Recipe, RunConfig, SpendPool, Spent, SubAgentTool, ToolDef, ToolHost, ToolOutcome,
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

/// One model call that reports `total` tokens (input and output).
fn usage(total: u64) -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(total * 2 / 3);
    u.output_tokens = Some(total - total * 2 / 3);
    E::final_response(u)
}

const CALL: u64 = 30;
const REMAINDER: u64 = 100;

/// A child that makes three calls of `CALL` tokens: two tool calls, then its answer.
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

fn one_child_tool(pool: &SpendPool) -> impl ToolHost + use<> {
    SubAgentTool::new("parent", pool.clone(), |_: &str, _: &str| {
        Some(Recipe::new(child_model(), Yielding, MemoryStore::new(), 8))
    })
}

fn parent_model() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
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
            usage(2),
        ],
        vec![E::text("done"), usage(2)],
    ]))
}

/// Two children at once: a `call_shared` over two tools, one per call id.
struct Fan<H> {
    slots: Vec<Arc<tokio::sync::Mutex<H>>>,
}
impl<H: ToolHost> ToolHost for Fan<H> {
    fn definitions(&self) -> Vec<ToolDef> {
        self.slots[0].try_lock().unwrap().definitions()
    }
    async fn call(&mut self, id: &str, name: &str, args: &serde_json::Value) -> ToolOutcome {
        let slot = self.slots[usize::from(id != "a1")].clone();
        slot.lock().await.call(id, name, args).await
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

/// What the pool holds after the parent's step, for a parent capped at `REMAINDER`.
async fn pooled_total<H: ToolHost>(pool: &SpendPool, tools: H) -> u64 {
    let mut d = Driver::new(
        "parent",
        parent_model(),
        tools,
        MemoryStore::new(),
        RunConfig::new(),
    );
    d.set_budget(PooledCap::capped(REMAINDER, pool.clone()), Spent::default());
    let mut run = d.open("go", 8).unwrap();
    let end = d.drive(&mut run).await.unwrap();
    assert!(matches!(end, End::Done(_) | End::Stopped), "{end:?}");
    pool.spent()
        .unwrap()
        .total()
        .expect("the children reported usage")
}

#[tokio::test]
async fn two_children_in_order_stay_within_the_remainder_and_one_call() {
    // The control: the same two calls, one after the other, are within the bound, and both children ran (the pool holds more than one child's spend).
    let pool = SpendPool::new();
    let total = pooled_total(&pool, one_child_tool(&pool)).await;
    assert!(total >= 2 * CALL, "the children spent {total}");
    assert!(total <= REMAINDER + CALL, "in order: {total}");
}

#[tokio::test]
async fn two_children_together_spend_at_most_the_parent_remainder_and_one_call() {
    let pool = SpendPool::new();
    let tools = Fan {
        slots: vec![
            Arc::new(tokio::sync::Mutex::new(one_child_tool(&pool))),
            Arc::new(tokio::sync::Mutex::new(one_child_tool(&pool))),
        ],
    };
    let total = pooled_total(&pool, tools).await;
    assert!(
        total <= REMAINDER + CALL,
        "two children together spent {total} under a parent remainder of {REMAINDER} (one call is {CALL})"
    );
}
