// SPDX-License-Identifier: MIT OR Apache-2.0
//! The depth limit of `SubAgentTool`: a sub-agent's own `agent_run` is refused unless the host raised the limit.

use std::sync::{Arc, Mutex};

use agent_loop::{
    Capabilities, MemoryStore, Model, ModelError, ModelRequest, ModelStream, Recipe, SessionStore,
    SpendPool, StoreError, SubAgentTool, ToolDef, ToolHost, ToolOutcome,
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

/// A tool at `depth` whose recipe table counts how often it is asked for a recipe.
fn tool_at(
    depth: usize,
    max: Option<usize>,
    asked: &Arc<Mutex<usize>>,
    store: &Shared,
) -> impl ToolHost {
    let (asked, store) = (asked.clone(), store.clone());
    let t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        *asked.lock().unwrap() += 1;
        Some(Recipe::new(answer("ok"), Ping, store.clone(), 4))
    })
    .at_depth(depth);
    match max {
        Some(m) => t.with_max_depth(m),
        None => t,
    }
}

#[tokio::test]
async fn a_top_level_tool_starts_a_child_with_the_default_limit() {
    let (asked, store) = (Arc::new(Mutex::new(0)), Shared::default());
    let mut t = tool_at(0, None, &asked, &store);
    let out = t.call("c1", "agent_run", &args()).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.text, "ok");
    assert_eq!(*asked.lock().unwrap(), 1);
}

#[tokio::test]
async fn a_tool_one_level_down_is_refused_with_the_default_limit_and_starts_nothing() {
    let (asked, store) = (Arc::new(Mutex::new(0)), Shared::default());
    let mut t = tool_at(1, None, &asked, &store);
    let out = t.call("c1", "agent_run", &args()).await;
    assert!(out.is_error);
    assert!(out.text.contains("depth limit"), "{}", out.text);
    assert_eq!(*asked.lock().unwrap(), 0, "no recipe is even asked for");
    assert!(store.load("p/c1").unwrap().is_none(), "no child session");
}

#[tokio::test]
async fn a_raised_limit_allows_exactly_that_many_levels() {
    let (asked, store) = (Arc::new(Mutex::new(0)), Shared::default());
    let mut one = tool_at(1, Some(2), &asked, &store);
    assert!(!one.call("c1", "agent_run", &args()).await.is_error);
    let mut two = tool_at(2, Some(2), &asked, &store);
    let out = two.call("c2", "agent_run", &args()).await;
    assert!(
        out.is_error && out.text.contains("depth limit"),
        "{}",
        out.text
    );
    assert_eq!(*asked.lock().unwrap(), 1);
}

#[tokio::test]
async fn a_limit_of_zero_refuses_even_the_top_level() {
    let (asked, store) = (Arc::new(Mutex::new(0)), Shared::default());
    let mut t = tool_at(0, Some(0), &asked, &store);
    assert!(t.call("c1", "agent_run", &args()).await.is_error);
    assert_eq!(*asked.lock().unwrap(), 0);
}

/// The whole path: a child whose own tool is a nested `agent_run` calls it, is told no, and still finishes.
#[tokio::test]
async fn a_child_that_calls_agent_run_is_told_no_and_finishes_without_a_grandchild() {
    let store = Shared::default();
    let grandchildren = Arc::new(Mutex::new(0));
    let (g, s) = (grandchildren.clone(), store.clone());
    let mut top = SubAgentTool::new("p", SpendPool::new(), move |_: &str, child: &str| {
        let (g, s2) = (g.clone(), s.clone());
        let nested = SubAgentTool::new(child, SpendPool::new(), move |_: &str, _: &str| {
            *g.lock().unwrap() += 1;
            Some(Recipe::new(answer("never"), Ping, s2.clone(), 4))
        })
        .at_depth(1);
        let model = Mock(MockCompletionModel::from_stream_turns([
            vec![
                E::tool_call(
                    "n1",
                    "agent_run",
                    serde_json::json!({"task":"x","role":"r"}),
                ),
                ten(),
            ],
            vec![E::text("done without help"), ten()],
        ]));
        Some(Recipe::new(model, nested, s.clone(), 4))
    });
    let out = top.call("c1", "agent_run", &args()).await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.text, "done without help");
    assert_eq!(*grandchildren.lock().unwrap(), 0);
    assert!(store.load("p/c1/n1").unwrap().is_none());
}
