// SPDX-License-Identifier: MIT OR Apache-2.0

//! agent-loop: a [`Driver`] that runs a tool-using model loop behind three traits you implement or pick:
//! [`Model`] (one streamed completion per request), [`ToolHost`] (the tools the model may call) and [`SessionStore`]
//! (where a run is saved).
//!
//! **A first run.** Build a [`Driver`] from a session id, a `Model`, a `ToolHost`, a store and a [`RunConfig`]; call
//! [`Driver::open`] with the prompt and a turn limit, then [`Driver::drive`] it. `drive` returns [`End::Done`] with the
//! model's final answer, or [`End::Stopped`] when a soft stop was taken (the run is saved). `examples/quickstart.rs`
//! in the repository is a complete program.
//!
//! ```
//! use agent_loop::{
//!     Capabilities, Driver, End, MemoryStore, Model, ModelError, ModelRequest, ModelStream, RunConfig, ToolDef,
//!     ToolHost, ToolOutcome,
//! };
//! use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};
//!
//! // Your model: turn a request into a streamed completion. Here, rig-core's scripted mock; for a real provider
//! // call its `stream` the same way: `ModelStream::from_rig(provider.stream(request.into_rig())?)`.
//! struct Scripted(MockCompletionModel);
//! impl Model for Scripted {
//!     fn capabilities(&self) -> Capabilities {
//!         Capabilities::default()
//!     }
//!     async fn stream(&self, r: ModelRequest) -> Result<ModelStream, ModelError> {
//!         Ok(ModelStream::from_rig(self.0.stream(r.into_rig())?))
//!     }
//! }
//!
//! // Your tools: what the model may call, and what each call returns.
//! struct Clock;
//! impl ToolHost for Clock {
//!     fn definitions(&self) -> Vec<ToolDef> {
//!         vec![ToolDef::new("now", "What time is it?", serde_json::json!({"type":"object","properties":{}}))]
//!     }
//!     async fn call(&mut self, _id: &str, _name: &str, _args: &serde_json::Value) -> ToolOutcome {
//!         ToolOutcome::ok("12:00")
//!     }
//! }
//!
//! # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
//! let model = Scripted(MockCompletionModel::from_stream_turns([
//!     vec![E::tool_call("t1", "now", serde_json::json!({})), E::final_response(Default::default())],
//!     vec![E::text("It is 12:00."), E::final_response(Default::default())],
//! ]));
//! let mut driver = Driver::new("demo", model, Clock, MemoryStore::new(), RunConfig::new());
//! let mut run = driver.open("What time is it?", 4).unwrap(); // prompt, turn limit
//! match driver.drive(&mut run).await.unwrap() {
//!     End::Done(answer) => assert_eq!(answer, "It is 12:00."),
//!     End::Stopped => unreachable!("nothing asked for a stop"),
//! }
//! # });
//! ```
//!
//! **Saving and resuming.** [`MemoryStore`] is for tests. [`BlobStore::new`] takes a `KeyedBlobs` backend (such as
//! `PersistBlobs`) and keeps a run across restarts: build a `Driver` with the same session id and store and call
//! [`Driver::open`] again; the saved run is loaded and the prompt and turn limit are used only when nothing is saved.
//!
//! **Control while it runs.** A [`RunControl`] handle (soft stop, inject), typed [`Event`]s through an [`EventSink`]
//! (with a [`Status`] fold), a [`Hook`] that can stop a run or allow, patch or deny a tool call, a [`ContextPolicy`]
//! (what each call sends), a summariser for dropped turns, and a token budget ([`TokenCap`], [`Spent`], [`StopReason`]).
//! Ready-made hooks: [`PathPolicy`], [`CommandPolicy`], [`NetworkPolicy`], [`SecretPolicy`].
//! To install several hooks, put them in a [`HookChain`]: it asks them in order, the first deny or stop wins.
//!
//! **Sandboxes.** [`AntSpawnSandbox`] runs commands in a `spawn` session over a copy of the project; changes are
//! staged and reach the host only through an approved write-back. (`spawn` is the sandboxed-process runner of the
//! antspawn project, <https://github.com/ThinkersJournal/antspawn>; the `antspawn` name on crates.io is a placeholder
//! (0.0.0, read 2026-12-20), so build it from that repository with `cargo build --release --bin spawn`, and give
//! [`AntSpawnSandbox::new`] the path of the executable.) In order: call
//! [`Sandbox::open_session`] with a [`Workspace`] (a root and a [`WorkspaceMode`]); the sandbox's public `session` field
//! then holds an [`AntSpawnSession`]; [`AntSpawnSession::exec`] runs a command in it and [`AntSpawnSession::changes`]
//! lists what it staged; [`StagedWriteBackTool`] applies the staged changes to the host only after an [`Approver`] says
//! yes; [`AntSpawnSession::close`] ends the session. `examples/writeback.rs` in the repository is a complete human-driven version (a terminal
//! [`Approver`], [`WritePolicy::Ask`], a [`MemoryLedger`], and [`write_back_staged`] over the session you ran `exec`
//! on); [`StagedWriteBackTool`] is the same call offered to a model as a tool, and it owns its session (build it from the session, a
//! [`WritePolicy`], your [`Approver`], a [`Ledger`] and, optionally, a run record; a `Driver` takes one `ToolHost`, so to
//! offer other tools as well, write a `ToolHost` that sends each call to the right one by tool name).
//! No [`Approver`] ships either: the safe choice for a run with nobody at a terminal is one that returns
//! [`Decision::Deny`], and with a person available it asks them outside the model's reach (see [`StagedWriteBackTool`], which
//! also shows running commands on the session it owns). `examples/persistent.rs` shows a `PersistAnt` store under a
//! `BlobStore` and a run resumed from it (needs the `persistant` feature).
//! **No durable [`Ledger`] ships**: [`MemoryLedger`] keeps the audit lines in memory, so implement `Ledger::record` to store
//! them. The run record (`Records`, such as a `RecordLog` over `PersistBlobs`) is separate: it holds the write-back intents
//! and outcomes that a check after an interruption reads, while the `Ledger` is the audit trail of what a person decided. `tests/antspawn_live.rs`
//! runs the sandbox path against a real `spawn`. (PersistAnt, the `persistant` crate on crates.io, is the storage layer behind `PersistBlobs` and the run records;
//! it is behind the `persistant` feature. You open its `Store` yourself, declaring `records_needs()`, and pass it to
//! `PersistBlobs::new`; this crate names no backend.)
//!
//! The run handle ([`Run`]), [`RunConfig`], [`ToolDef`], [`Capabilities`], [`Message`], [`ModelRequest`],
//! [`ModelStream`] and [`ModelError`] are this crate's own types; rig-core's types show only in the conversions a
//! rig-backed `Model` calls. A saved session belongs to the engine that wrote it: a different engine cannot resume it.
//!
//! `FileStore` and `FileInbox` are not in this crate; naming either is a compile error:
//!
//! ```compile_fail,E0432
//! use agent_loop::FileStore;
//! ```
//!
//! ```compile_fail,E0432
//! use agent_loop::FileInbox;
//! ```
//!
//! A [`ModelStream`] is built with `ModelStream::from_rig`; its field is private, so a stream that is not rig's cannot be
//! wrapped by naming the type:
//!
//! ```compile_fail,E0603
//! let _ = agent_loop::ModelStream(todo!());
//! ```

mod antspawn;
mod argtext;
mod blobinbox;
mod blobstore;
mod budget;
mod changeset;
mod commandpolicy;
mod context;
mod control;
mod driver;
mod events;
mod hook;
mod inbox;
mod journal;
mod message;
mod model;
mod names;
mod networkpolicy;
mod pathpolicy;
mod records;
mod run;
mod secretpolicy;
mod stagedwriteback;
mod store;
mod subagent;
mod tooldef;
mod workspace;
mod writeback;

pub use antspawn::{
    AntSpawnSandbox, AntSpawnSession, Applied, ChildLines, ExecResult, Lines, PathWhy,
    SessionError, Staged, StagedFile, expect_opened, staged_set_hash,
};
pub use blobinbox::BlobInbox;
pub use blobstore::BlobStore;
pub use budget::{
    BudgetDecision, BudgetPolicy, PoolPoisoned, PooledCap, Slice, SpendPool, Spent, TokenCap,
};
pub use changeset::{
    ApplyError, Change, ChangeSet, Conflict, FileStamp, Kind, Manifest, RealTree, Reason, WorkCopy,
    apply, diff, hash_bytes,
};
pub use commandpolicy::{CommandPolicy, CommandPolicyError};
pub use context::{ContextPolicy, KeepRecent, Summarise};
pub use control::RunControl;
pub use driver::{Driver, DriverError, End, Model, SummaryCache, ToolHost, ToolOutcome};
pub use events::{Activity, Event, EventLog, EventSink, Status, Step};
pub use hook::{Hook, HookChain, ModelDecision, StopReason, ToolCall, ToolDecision};
pub use inbox::{Inbox, InboxError, MemoryInbox, Queued};
pub use journal::Journal;
pub use message::{Message, MessageToolCall, MessageToolResult, Role};
pub use model::{ModelError, ModelRequest, ModelStream};
pub use networkpolicy::{NetworkPolicy, NetworkPolicyError};
pub use pathpolicy::{PathPolicy, PathPolicyError};
pub use records::{
    KeyedBlobs, Listing, MemoryBlobs, MemoryRecords, RecordLog, Records, RecordsError, ResumeFacts,
    Stored, WorkspaceRecord,
};
#[cfg(feature = "persistant")]
pub use records::{PersistBlobs, RegistryBlobs, durable_records_needs, records_needs};
pub use run::{Run, RunConfig};
pub use secretpolicy::{SecretPolicy, SecretPolicyError};
pub use stagedwriteback::{
    StagedWriteBackTool, change_set_from_staged, write_back_staged, write_back_staged_recorded,
};
pub use store::{MemoryStore, SessionStore, StoreError};
pub use subagent::{
    AgentLedger, CountingLedger, DeclineCounter, Recipe, SUBAGENT_TOOL, SubAgentTool,
};
pub use tooldef::{Capabilities, ToolDef};
pub use workspace::{
    ApprovalStore, MemoryApprovals, PolicyError, Sandbox, SandboxError, Selection, Why, Workspace,
    WorkspaceMode, open_workspace, policy_hash, requested_mode, select_mode,
};
pub use writeback::{
    Approver, Decision, FsLedger, Ledger, LedgerError, LedgerLine, MemoryLedger, Recorded,
    RecordedWriteBackTool, Recovery, ResumeReport, TOOL_NAME, WriteBack, WriteBackTool,
    WritePolicy, check_resume, recover_unfinished, write_back, write_back_recorded,
};
