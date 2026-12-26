// SPDX-License-Identifier: MIT OR Apache-2.0
//! A sub-agent: a second [`Driver`] run started by a tool call (`docs/SUBAGENTS.md`).
//!
//! [`SubAgentTool`] is a [`ToolHost`] offering one tool, `agent_run { task, role }`. The model names a **role**; the host's recipe function
//! turns a role into a [`Recipe`] (model, tools, store, limits). The model cannot pass a model name, a tool list or a limit: any other
//! argument is not read. The call runs the child to its end and returns its answer as the tool outcome. The child's session id is
//! `<parent session>/<tool call id>`, so a restarted parent that issues the same call builds the child over the same store and
//! [`Driver::open`] resumes its saved run.
//!
//! **Tokens.** The child runs under a [`PooledCap`] over the recipe's own [`SpendPool`] (for its own sub-agents). Its cap is the recipe's `token_cap`,
//! or what the parent has left ([`SpendPool::remaining`], from the parent's [`PooledCap::capped`]) if that is less; a parent with nothing left
//! declines the call without starting the child. With no cap anywhere the spend is still counted. When it ends, its total is added once to the pool given to
//! [`SubAgentTool::new`]; a parent whose budget is a [`PooledCap`] over that pool counts it at its next model-call boundary.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::budget::{PooledCap, SpendPool, Spent, TokenCap};
use crate::driver::{Driver, End, Model, ToolHost, ToolOutcome};
use crate::events::{Event, EventSink};
use crate::hook::{Hook, StopReason};
use crate::run::RunConfig;
use crate::store::SessionStore;
use crate::tooldef::ToolDef;
use crate::writeback::{Ledger, LedgerError, LedgerLine};

/// The name of the one tool.
pub const SUBAGENT_TOOL: &str = "agent_run";

/// What the host registers for one role: everything about the child except the task, which the model supplies.
pub struct Recipe<M, T, S> {
    pub model: M,
    pub tools: T,
    /// Where the child's run is saved. Over a store whose state outlives the value (a database, files), a second child with the same
    /// session id resumes the saved run.
    pub store: S,
    pub config: RunConfig,
    /// The most model calls the child gets (the argument of its own [`Driver::open`]).
    pub max_turns: usize,
    /// The most tokens the child may spend, counting its own sub-agents'. `None`: no cap (its spend is still counted and reaches the parent).
    pub token_cap: Option<u64>,
    /// The pool the child's own tools add to (a sub-agent of this child shares it). A new pool by default.
    pub pool: SpendPool,
    /// The counter the child's write-back tool's ledger feeds (wrap that ledger in a [`CountingLedger`] over the same counter). When the child ends and the counter
    /// went up, the parent's outcome is an error: a person declined the child's write-back. `None`: declines are not looked for.
    pub declines: Option<DeclineCounter>,
    /// Where the child's events go, each wrapped as [`Event::Child`] with the child's session id. `None`: they are dropped.
    pub events: Option<Box<dyn EventSink>>,
}

impl<M, T, S> Recipe<M, T, S> {
    pub fn new(model: M, tools: T, store: S, max_turns: usize) -> Self {
        Self {
            model,
            tools,
            store,
            config: RunConfig::new(),
            max_turns,
            token_cap: None,
            pool: SpendPool::new(),
            declines: None,
            events: None,
        }
    }
}

/// How many write-backs were declined or refused, counted from ledger lines by a [`CountingLedger`]. Clones share one count.
#[derive(Clone, Debug, Default)]
pub struct DeclineCounter(Arc<AtomicUsize>);

impl DeclineCounter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Declines counted so far.
    pub fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// A [`Ledger`] that passes every line to `inner` and counts the ones that say a write-back did not happen because a person said no or the policy
/// does not allow it (outcomes `denied`, `policy-deny`, `not-copy-back`) in a [`DeclineCounter`].
pub struct CountingLedger<G> {
    inner: G,
    counter: DeclineCounter,
}

impl<G> CountingLedger<G> {
    pub fn new(inner: G, counter: DeclineCounter) -> Self {
        Self { inner, counter }
    }
}

impl<G: Ledger> Ledger for CountingLedger<G> {
    fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError> {
        if matches!(
            line.outcome.as_str(),
            "denied" | "policy-deny" | "not-copy-back"
        ) {
            self.counter.0.fetch_add(1, Ordering::SeqCst);
        }
        self.inner.record(line)
    }
}

/// A [`Ledger`] that names `agent` (a sub-agent's session id) on every line it passes to `inner`, unless the line already names one.
pub struct AgentLedger<G> {
    agent: String,
    inner: G,
}

impl<G> AgentLedger<G> {
    pub fn new(agent: impl Into<String>, inner: G) -> Self {
        Self {
            agent: agent.into(),
            inner,
        }
    }

    /// The ledger underneath.
    pub fn into_inner(self) -> G {
        self.inner
    }
}

impl<G: Ledger> Ledger for AgentLedger<G> {
    fn record(&mut self, mut line: LedgerLine) -> Result<(), LedgerError> {
        if line.agent.is_none() {
            line.agent = Some(self.agent.clone());
        }
        self.inner.record(line)
    }
}

/// Wraps each event of one child as [`Event::Child`] for the sink the host gave its recipe.
struct ChildSink {
    agent: String,
    inner: Box<dyn EventSink>,
}

impl EventSink for ChildSink {
    fn emit(&mut self, event: Event) {
        self.inner.emit(Event::Child {
            agent: self.agent.clone(),
            event: Box::new(event),
        });
    }
}

/// Records why the child stopped, for the outcome the parent's model reads.
struct Capture(Arc<Mutex<Option<StopReason>>>);
impl Hook for Capture {
    fn on_stop(&mut self, why: &StopReason) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(why.clone());
    }
}

/// Ties the recipe's types to the tool without owning any of them.
type Types<M, T, S> = PhantomData<fn() -> (M, T, S)>;

/// The `agent_run` tool. `recipes` maps `(role, child session id)` to a [`Recipe`], or `None` for a role the host did not register.
pub struct SubAgentTool<M, T, S, F> {
    parent_session: String,
    pool: SpendPool,
    recipes: Mutex<F>,
    roles: String,
    depth: usize,
    max_depth: usize,
    _types: Types<M, T, S>,
}

impl<M, T, S, F> SubAgentTool<M, T, S, F>
where
    F: FnMut(&str, &str) -> Option<Recipe<M, T, S>>,
{
    /// `parent_session` is the parent's own session id (the prefix of every child's); `pool` is the pool the parent's [`PooledCap`] reads.
    pub fn new(parent_session: impl Into<String>, pool: SpendPool, recipes: F) -> Self {
        Self {
            parent_session: parent_session.into(),
            pool,
            recipes: Mutex::new(recipes),
            roles: String::new(),
            depth: 0,
            max_depth: 1,
            _types: PhantomData,
        }
    }

    /// How many sub-agent levels sit above this tool: 0 for the top-level agent's tool (the default), 1 for the tool a sub-agent is given, and so on.
    /// A recipe that gives its sub-agent an `agent_run` of its own builds it with `.at_depth(1)`.
    pub fn at_depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// How many levels of sub-agents may start (default 1: the top-level agent's children may not start their own). A call at `depth >= max_depth`
    /// is an error and starts nothing.
    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// Text added to the tool's description so the model knows the role names, e.g. `"roles: reviewer (reads code), tester (runs tests)"`.
    pub fn with_roles_text(mut self, roles: impl Into<String>) -> Self {
        self.roles = roles.into();
        self
    }
}

fn stop_text(why: Option<StopReason>) -> String {
    match why {
        Some(StopReason::Budget(why)) => why,
        Some(StopReason::UsageUnreported) => {
            "its provider reported no usage, so its spend cannot be counted".to_string()
        }
        Some(StopReason::Soft) => "it was asked to stop".to_string(),
        Some(StopReason::Hook(why)) => why,
        None => "it stopped".to_string(),
    }
}

impl<M, T, S, F> ToolHost for SubAgentTool<M, T, S, F>
where
    M: Model,
    T: ToolHost,
    S: SessionStore,
    F: FnMut(&str, &str) -> Option<Recipe<M, T, S>>,
{
    fn definitions(&self) -> Vec<ToolDef> {
        let mut description = "Run a sub-agent on a task and get its answer.".to_string();
        if !self.roles.is_empty() {
            description.push(' ');
            description.push_str(&self.roles);
        }
        vec![ToolDef::new(
            SUBAGENT_TOOL,
            description,
            serde_json::json!({
                "type": "object",
                "properties": {
                    "task": {"type": "string", "description": "what the sub-agent should do"},
                    "role": {"type": "string", "description": "which kind of sub-agent"}
                },
                "required": ["task", "role"]
            }),
        )]
    }

    async fn call(&mut self, id: &str, name: &str, args: &serde_json::Value) -> ToolOutcome {
        if name != SUBAGENT_TOOL {
            return ToolOutcome::error(format!("unknown tool {name}"));
        }
        self.run_agent(id, args).await
    }

    /// Calls of one step run together, each child over its own slice of the parent's pool.
    fn call_shared(
        &self,
        id: &str,
        name: &str,
        args: &serde_json::Value,
    ) -> Option<impl Future<Output = ToolOutcome>> {
        if name != SUBAGENT_TOOL {
            return None;
        }
        let (id, args) = (id.to_string(), args.clone());
        Some(async move { self.run_agent(&id, &args).await })
    }
}

impl<M, T, S, F> SubAgentTool<M, T, S, F>
where
    M: Model,
    T: ToolHost,
    S: SessionStore,
    F: FnMut(&str, &str) -> Option<Recipe<M, T, S>>,
{
    /// One `agent_run` call, from `call` (one at a time) and from `call_shared` (several together).
    async fn run_agent(&self, id: &str, args: &serde_json::Value) -> ToolOutcome {
        let (Some(task), Some(role)) = (
            args.get("task").and_then(|v| v.as_str()),
            args.get("role").and_then(|v| v.as_str()),
        ) else {
            return ToolOutcome::error("agent_run needs a string `task` and a string `role`");
        };
        if self.depth >= self.max_depth {
            return ToolOutcome::error(format!(
                "the sub-agent was not started: the depth limit is {} and this call is at depth {}",
                self.max_depth, self.depth
            ));
        }
        // What the parent has left (its cap minus what it spent at its last boundary minus what its children spent), if its pool was told a cap.
        let left = match self.pool.remaining() {
            Ok(left) => left,
            Err(e) => {
                return ToolOutcome::error(format!("the sub-agent was not started: {e}"));
            }
        };
        if left == Some(0) {
            return ToolOutcome::error(
                "the sub-agent was not started: the parent has no tokens left under its cap",
            );
        }
        let child_session = format!("{}/{id}", self.parent_session);
        let recipe = {
            let mut recipes = self.recipes.lock().unwrap_or_else(|e| e.into_inner());
            (*recipes)(role, &child_session)
        };
        let Some(recipe) = recipe else {
            return ToolOutcome::error(format!("unknown role {role}"));
        };
        let Recipe {
            model,
            tools,
            store,
            config,
            max_turns,
            token_cap,
            pool,
            declines,
            events,
        } = recipe;
        // Take the child's slice now, so a sibling started meanwhile is sized from what is left of it (`docs/SPENDPOOL-SLICES.md`).
        let slice = match self.pool.reserve(token_cap) {
            Ok(slice) => slice,
            Err(e) => {
                return ToolOutcome::error(format!("the sub-agent was not started: {e}"));
            }
        };
        if slice.amount() == Some(0) {
            return ToolOutcome::error(
                "the sub-agent was not started: the parent has no tokens left under its cap",
            );
        }
        let declined_before = declines.as_ref().map_or(0, DeclineCounter::count);

        let stopped = Arc::new(Mutex::new(None));
        let mut driver = Driver::new(child_session.clone(), model, tools, store, config);
        if let Some(sink) = events {
            driver.set_sink(ChildSink {
                agent: child_session,
                inner: sink,
            });
        }
        driver.set_hook(Capture(stopped.clone()));
        // The child's cap: its recipe's, or what the parent has left if that is less (the slice). Told to the child's pool so its own sub-agents are sized the same way.
        let cap = slice.amount();
        let policy = match cap {
            Some(cap) => PooledCap::capped(cap, pool.clone()),
            None => PooledCap::new(TokenCap::new(u64::MAX), pool.clone()),
        };
        driver.set_budget(policy, Spent::default());
        let result = match driver.open(task, max_turns) {
            Ok(mut run) => driver.drive(&mut run).await,
            Err(e) => Err(e),
        };

        // What the child spent (its own calls plus its own sub-agents') reaches the parent's pool once, whatever the ending.
        let own = driver.spent().unwrap_or_default();
        let counted = pool.combined(&own).and_then(|total| slice.settle(&total));
        if let Err(e) = counted {
            return ToolOutcome::error(format!("the sub-agent's spend could not be counted: {e}"));
        }

        match result {
            Ok(End::Done(text)) => {
                let declined = declines.as_ref().map_or(0, DeclineCounter::count) > declined_before;
                if declined {
                    ToolOutcome::error(format!(
                        "the sub-agent's write-back was declined and the real project is untouched; its answer: {text}"
                    ))
                } else {
                    ToolOutcome::ok(text)
                }
            }
            Ok(End::Stopped) => {
                let why = stop_text(stopped.lock().unwrap_or_else(|e| e.into_inner()).take());
                ToolOutcome::error(format!("the sub-agent stopped before it finished: {why}"))
            }
            Err(e) => ToolOutcome::error(format!("the sub-agent failed: {e}")),
        }
    }
}
