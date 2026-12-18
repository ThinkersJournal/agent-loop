// SPDX-License-Identifier: MIT OR Apache-2.0
//! The in-run token cap: the boundary (cap-1, cap, cap+1), a cap that stops a run at a model-call boundary, and a resume that
//! carries the running total in from the host. Against a mock model, not a provider.

use std::sync::Arc;

use agent_loop::{
    BudgetDecision, BudgetPolicy, Capabilities, Driver, End, Event, EventLog, MemoryStore, Model,
    ModelError, ModelRequest, ModelStream, Spent, StopReason, TokenCap, ToolDef, ToolHost,
    ToolOutcome,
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

/// Two tool turns and a final answer: three model calls, 30 tokens in all.
fn three_calls() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "ping", serde_json::json!({})), ten()],
        vec![E::tool_call("t2", "ping", serde_json::json!({})), ten()],
        vec![E::text("done"), ten()],
    ]))
}

fn cfg() -> agent_loop::RunConfig {
    agent_loop::RunConfig::new().max_turns(8)
}

fn spent(total: u64) -> Spent {
    Spent {
        input: Some(total),
        output: None,
        unsplit: None,
    }
}

#[test]
fn the_cap_boundary_is_cap_minus_one_continues_cap_and_above_stop() {
    let mut p = TokenCap::new(100);
    assert_eq!(p.check(&spent(99)), BudgetDecision::Continue);
    assert!(matches!(p.check(&spent(100)), BudgetDecision::Stop(_)));
    assert!(matches!(p.check(&spent(101)), BudgetDecision::Stop(_)));
}

#[test]
fn the_warn_boundary_and_unknown_spend() {
    let mut p = TokenCap::new(100).warn_at(80);
    assert_eq!(p.check(&spent(79)), BudgetDecision::Continue);
    assert!(matches!(p.check(&spent(80)), BudgetDecision::Warn(_)));
    assert!(matches!(p.check(&spent(99)), BudgetDecision::Warn(_)));
    assert!(matches!(p.check(&spent(100)), BudgetDecision::Stop(_)));
    // Nothing ever reported is unknown, not zero and not over: this policy alone does not stop on it.
    assert_eq!(p.check(&Spent::default()), BudgetDecision::Continue);
    // Input and output are summed.
    let both = Spent {
        input: Some(60),
        output: Some(40),
        unsplit: None,
    };
    assert!(matches!(p.check(&both), BudgetDecision::Stop(_)));
}

#[tokio::test]
async fn a_token_cap_stops_the_run_at_a_boundary_and_it_resumes_with_the_carried_total() {
    let log = EventLog::default();
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_sink(log.clone());
    d.set_budget(TokenCap::new(20), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    // Call 1 and 2 spend 10 each; the check before call 3 sees 20 and stops. Two calls ran, none after.
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    let calls = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::ModelCall { .. }))
        .count();
    assert_eq!(calls, 2);
    let carried = d.spent().unwrap();
    assert_eq!(
        carried,
        Spent {
            input: Some(12),
            output: Some(8),
            unsplit: None,
        }
    );
    let store = d.store;

    // The host carries the total into a new driver over the saved run, with a higher cap; the run finishes.
    let rest = Mock(MockCompletionModel::from_stream_turns([vec![
        E::text("done"),
        ten(),
    ]]));
    let mut d2 = Driver::new("s", rest, Ping, store, cfg());
    d2.set_budget(TokenCap::new(40), carried);
    let mut r2 = d2.open("ignored", 8).unwrap();
    assert_eq!(d2.drive(&mut r2).await.unwrap(), End::Done("done".into()));
    assert_eq!(d2.spent().unwrap().total(), Some(30));
}

#[tokio::test]
async fn one_below_the_cap_does_not_stop_and_the_stop_reaches_the_hook() {
    // Cap 21: after two calls the total is 20, one below it, so call 3 happens.
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_budget(TokenCap::new(21), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));

    // The wrap-up is told why.
    struct Why(Arc<std::sync::Mutex<Option<StopReason>>>);
    impl agent_loop::Hook for Why {
        fn on_stop(&mut self, why: &StopReason) {
            *self.0.lock().unwrap() = Some(why.clone());
        }
    }
    let seen = Arc::new(std::sync::Mutex::new(None));
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_hook(Why(seen.clone()));
    d.set_budget(TokenCap::new(20), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    assert!(matches!(
        seen.lock().unwrap().as_ref(),
        Some(StopReason::Budget(_))
    ));
}

#[tokio::test]
async fn a_warning_is_an_event_and_the_run_goes_on() {
    let log = EventLog::default();
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    d.set_sink(log.clone());
    d.set_budget(TokenCap::new(1000).warn_at(20), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    let warns = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::BudgetWarning { .. }))
        .count();
    assert_eq!(warns, 1, "only the boundary before call 3 is at 20");
}

#[tokio::test]
async fn without_a_budget_nothing_changes_and_spent_is_none() {
    let mut d = Driver::new("s", three_calls(), Ping, MemoryStore::new(), cfg());
    assert!(d.spent().is_none());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
}

/// A reply with exactly these usage fields.
fn reply(input: Option<u64>, output: Option<u64>, total: Option<u64>) -> E {
    let mut u = Usage::default();
    u.input_tokens = input;
    u.output_tokens = output;
    u.total_tokens = total;
    E::final_response(u)
}

/// Three model calls (two tool turns, then the answer), each reporting `usage`.
fn calls_reporting(usage: impl Fn() -> E) -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("t1", "ping", serde_json::json!({})), usage()],
        vec![E::tool_call("t2", "ping", serde_json::json!({})), usage()],
        vec![E::text("done"), usage()],
    ]))
}

/// Drive with a cap of 20 and say how many calls ran and how it ended.
async fn run_with_cap_20(model: Mock) -> (End, usize, Spent) {
    let log = EventLog::default();
    let mut d = Driver::new("s", model, Ping, MemoryStore::new(), cfg());
    d.set_sink(log.clone());
    d.set_budget(TokenCap::new(20), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    let end = d.drive(&mut run).await.unwrap();
    let calls = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::ModelCall { .. }))
        .count();
    (end, calls, d.spent().unwrap())
}

#[tokio::test]
async fn a_provider_that_reports_only_a_total_hits_the_cap() {
    let (end, calls, spent) =
        run_with_cap_20(calls_reporting(|| reply(None, None, Some(10)))).await;
    assert_eq!((end, calls), (End::Stopped, 2));
    assert_eq!(spent.total(), Some(20));
    assert_eq!(
        (spent.input, spent.output, spent.unsplit),
        (None, None, Some(20))
    );
}

#[tokio::test]
async fn input_and_output_only_hit_the_cap() {
    let (end, calls, spent) =
        run_with_cap_20(calls_reporting(|| reply(Some(6), Some(4), None))).await;
    assert_eq!((end, calls), (End::Stopped, 2));
    assert_eq!(spent.total(), Some(20));
}

#[tokio::test]
async fn with_all_three_input_plus_output_wins_even_when_the_total_disagrees() {
    // 6 + 4 = 10 per call, but the provider's total says 99: input + output is the spend.
    let (end, calls, spent) =
        run_with_cap_20(calls_reporting(|| reply(Some(6), Some(4), Some(99)))).await;
    assert_eq!((end, calls), (End::Stopped, 2));
    assert_eq!(spent.total(), Some(20));
    assert_eq!(spent.unsplit, None);
    // And a total below input + output does not lower the spend.
    let (_, _, spent) = run_with_cap_20(calls_reporting(|| reply(Some(6), Some(4), Some(1)))).await;
    assert_eq!(spent.total(), Some(20));
}

#[tokio::test]
async fn one_counter_and_a_larger_total_counts_the_total() {
    // Only output (4) and a total of 10: spend is at least 10 per call, so 4 + 6 unsplit.
    let (end, calls, spent) =
        run_with_cap_20(calls_reporting(|| reply(None, Some(4), Some(10)))).await;
    assert_eq!((end, calls), (End::Stopped, 2));
    assert_eq!(spent.total(), Some(20));
    assert_eq!((spent.output, spent.unsplit), (Some(8), Some(12)));
}

#[tokio::test]
async fn a_capped_run_stops_after_the_first_response_that_reports_no_usage() {
    // Cap 20 would allow 3 calls of 0; the run stops before call 2 because call 1 reported nothing.
    let seen = Arc::new(std::sync::Mutex::new(None));
    struct Why(Arc<std::sync::Mutex<Option<StopReason>>>);
    impl agent_loop::Hook for Why {
        fn on_stop(&mut self, why: &StopReason) {
            *self.0.lock().unwrap() = Some(why.clone());
        }
    }
    let log = EventLog::default();
    let mut d = Driver::new(
        "s",
        calls_reporting(|| reply(None, None, None)),
        Ping,
        MemoryStore::new(),
        cfg(),
    );
    d.set_sink(log.clone());
    d.set_hook(Why(seen.clone()));
    d.set_budget(TokenCap::new(20), Spent::default());
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Stopped);
    let calls = log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::ModelCall { .. }))
        .count();
    assert_eq!(calls, 1);
    assert_eq!(d.spent().unwrap(), Spent::default());
    assert_eq!(
        seen.lock().unwrap().clone(),
        Some(StopReason::UsageUnreported)
    );
}

#[tokio::test]
async fn the_named_opt_out_keeps_a_capped_run_going_without_usage() {
    let mut d = Driver::new(
        "s",
        calls_reporting(|| reply(None, None, None)),
        Ping,
        MemoryStore::new(),
        cfg(),
    );
    d.set_budget(TokenCap::new(20), Spent::default());
    d.allow_unreported_usage();
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
    assert_eq!(d.spent().unwrap().total(), None);
}

#[tokio::test]
async fn an_uncapped_run_is_unaffected_by_missing_usage() {
    let mut d = Driver::new(
        "s",
        calls_reporting(|| reply(None, None, None)),
        Ping,
        MemoryStore::new(),
        cfg(),
    );
    let mut run = d.open("q", 8).unwrap();
    assert_eq!(d.drive(&mut run).await.unwrap(), End::Done("done".into()));
}

#[tokio::test]
async fn a_run_that_reports_some_usage_is_not_stopped_as_unreported() {
    // Totals only counts as reported: the stop is the cap's, not the unreported-usage stop.
    let (end, calls, _) = run_with_cap_20(calls_reporting(|| reply(None, None, Some(10)))).await;
    assert_eq!((end, calls), (End::Stopped, 2));
}

#[tokio::test]
async fn a_total_at_or_below_the_one_counter_present_adds_nothing_extra() {
    // Only output (10) and a total of 1, or of 10: the counter already says 10; the total adds nothing.
    for total in [1, 10] {
        let (end, calls, spent) =
            run_with_cap_20(calls_reporting(|| reply(None, Some(10), Some(total)))).await;
        assert_eq!((end, calls), (End::Stopped, 2), "total {total}");
        assert_eq!(spent.total(), Some(20), "total {total}");
        assert_eq!(spent.unsplit, None, "total {total}");
    }
}
