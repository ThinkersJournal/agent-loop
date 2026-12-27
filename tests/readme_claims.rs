// SPDX-License-Identifier: MIT OR Apache-2.0
//! Tests for README sentences that had no test (`docs/README-CLAIMS.md`): a cap does not stop a run that finishes on the call
//! that crosses it, `open` takes its prompt and turn limit only when nothing is saved, and the quickstart example runs.

use agent_loop::{
    Capabilities, Driver, DriverError, End, MemoryStore, Model, ModelError, ModelRequest,
    ModelStream, RunConfig, Spent, TokenCap, ToolDef, ToolHost, ToolOutcome, WriteBackTool,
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

/// 6 tokens in, 4 out: 10 per call.
fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

/// Two tool turns and a final answer: three model calls.
fn three_calls() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "ping", serde_json::json!({})), ten()],
        vec![E::tool_call("t2", "ping", serde_json::json!({})), ten()],
        vec![E::text("done"), ten()],
    ]))
}

fn cfg() -> RunConfig {
    RunConfig::new()
}

#[tokio::test]
async fn a_run_that_finishes_on_the_call_that_crosses_the_cap_is_not_stopped() {
    // One call spends 10 against a cap of 5 and ends the run: the cap is crossed and the run is Done, not Stopped.
    let one = Mock(MockCompletionModel::from_stream_turns([vec![
        E::text("done"),
        ten(),
    ]]));
    let mut d = Driver::new("s", one, Ping, MemoryStore::new(), cfg());
    d.set_budget(TokenCap::new(5), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    assert_eq!(d.spent().unwrap().total(), Some(10), "the cap was crossed");

    // Control: the same cap over a run that needs a second call does stop it, at the next boundary.
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_budget(TokenCap::new(5), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
}

#[tokio::test]
async fn open_takes_its_prompt_and_turn_limit_only_when_nothing_is_saved() {
    // Save a run: one call, then a cap of 5 stops it.
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_budget(TokenCap::new(5), Spent::default());
    let mut run = d.open("original prompt", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    let store = d.store;

    // Resume with another prompt and a turn limit of 1: the saved run is used, so its history names the original prompt and
    // the run still takes two more model calls (a limit of 1 would refuse the second).
    let rest = Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t2", "ping", serde_json::json!({})), ten()],
        vec![E::text("done"), ten()],
    ]));
    let mut d2 = Driver::new("s", rest, Ping, store, cfg());
    let mut r2 = d2.open("another prompt", 1).unwrap();
    let history = r2.history_json().unwrap();
    assert!(history.contains("original prompt"), "{history}");
    assert!(!history.contains("another prompt"), "{history}");
    assert_eq!(d2.drive(&mut r2).await.unwrap(), End::Done("done".into()));

    // Control: with nothing saved, the same arguments are used: the prompt is in the history and a limit of 1 refuses the run.
    let mut d3 = Driver::new("fresh", three_calls(), Ping, MemoryStore::new(), cfg());
    let mut r3 = d3.open("another prompt", 1).unwrap();
    assert!(r3.history_json().unwrap().contains("another prompt"));
    let out: Result<End, DriverError> = d3.drive(&mut r3).await;
    assert!(
        out.is_err(),
        "a turn limit of 1 stops a run that needs three calls"
    );
}

#[test]
fn the_quickstart_example_runs_and_prints_its_scripted_answer() {
    // The README's `cargo run --example quickstart`, run the way the README says (cargo sets `CARGO` for tests).
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = std::process::Command::new(cargo)
        .args([
            "run",
            "--locked",
            "--all-features",
            "--example",
            "quickstart",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{:?}\n{err}", out.status);
    assert!(text.contains("It is 12:00."), "{text}");
}

/// `WriteBackTool` has exactly these fields and none of them is a record log: naming them all is a compile-time pin, so a
/// new field (a log, say) stops this file building until the README sentence is changed with it.
#[test]
fn a_write_back_tool_has_these_fields_and_no_record_log() {
    #[allow(dead_code)]
    fn names_every_field<W, R, A, L>(t: WriteBackTool<W, R, A, L>) {
        let WriteBackTool {
            mode: _,
            policy: _,
            base: _,
            work: _,
            real: _,
            approver: _,
            ledger: _,
            manifest_of: _,
        } = t;
    }
}

/// The README says `EventLog::events()` returns a `Vec<Event>` and that `Event` is `Debug` and `Clone`; this stops compiling if not.
#[test]
fn an_event_log_returns_a_vec_of_debug_clone_events() {
    fn debug_clone<T: std::fmt::Debug + Clone>() {}
    debug_clone::<agent_loop::Event>();
    let log = agent_loop::EventLog::new();
    let events: Vec<agent_loop::Event> = log.events();
    assert!(events.is_empty());
}
