// SPDX-License-Identifier: MIT OR Apache-2.0
//! `HookChain`: several hooks in order; the first deny or stop wins, patches and rewrites feed the next hook, every hook is told of a stop.
use std::sync::{Arc, Mutex};

use agent_loop::{Hook, HookChain, ModelDecision, StopReason, ToolCall, ToolDecision, ToolOutcome};
use serde_json::{Value, json};

type Log = Arc<Mutex<Vec<String>>>;

/// A hook that records what it was asked and answers from its fields.
struct Probe {
    name: &'static str,
    log: Log,
    deny: Option<&'static str>,
    patch: Option<Value>,
    stop: Option<&'static str>,
    rewrite: Option<&'static str>,
}
impl Probe {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            log: log.clone(),
            deny: None,
            patch: None,
            stop: None,
            rewrite: None,
        }
    }
    fn note(&self, what: String) {
        self.log
            .lock()
            .unwrap()
            .push(format!("{}:{what}", self.name));
    }
}
impl Hook for Probe {
    fn before_model(&mut self, turn: u64) -> ModelDecision {
        self.note(format!("model{turn}"));
        match self.stop {
            Some(s) => ModelDecision::Stop(s.into()),
            None => ModelDecision::Continue,
        }
    }
    fn before_tool(&mut self, call: ToolCall<'_>) -> ToolDecision {
        self.note(format!("tool{}", call.args));
        if let Some(d) = self.deny {
            return ToolDecision::Deny(d.into());
        }
        match &self.patch {
            Some(p) => ToolDecision::Patch(p.clone()),
            None => ToolDecision::Allow,
        }
    }
    fn after_tool(&mut self, _: ToolCall<'_>, outcome: &ToolOutcome) -> Option<ToolOutcome> {
        self.note(format!("after:{}", outcome.text));
        self.rewrite.map(ToolOutcome::ok)
    }
    fn on_stop(&mut self, why: &StopReason) {
        self.note(format!("stop:{why:?}"));
    }
}

fn log() -> Log {
    Log::default()
}
fn entries(l: &Log) -> Vec<String> {
    l.lock().unwrap().clone()
}
fn call(args: &Value) -> ToolCall<'_> {
    ToolCall {
        id: "c1",
        name: "ping",
        args,
    }
}

#[test]
fn an_empty_chain_allows_continues_and_keeps_the_outcome() {
    let mut c = HookChain::new();
    let a = json!({});
    assert_eq!(c.before_model(1), ModelDecision::Continue);
    assert_eq!(c.before_tool(call(&a)), ToolDecision::Allow);
    assert_eq!(c.after_tool(call(&a), &ToolOutcome::ok("x")), None);
}

#[test]
fn the_first_deny_wins_and_later_hooks_are_not_asked() {
    let l = log();
    let mut first = Probe::new("a", &l);
    first.deny = Some("no from a");
    let mut c = HookChain::new().with(first).with(Probe::new("b", &l));
    let a = json!({"x": 1});
    assert_eq!(
        c.before_tool(call(&a)),
        ToolDecision::Deny("no from a".into())
    );
    assert_eq!(entries(&l), vec![r#"a:tool{"x":1}"#]);
}

#[test]
fn a_deny_after_an_allow_still_wins() {
    let l = log();
    let mut second = Probe::new("b", &l);
    second.deny = Some("no from b");
    let mut c = HookChain::new().with(Probe::new("a", &l)).with(second);
    let a = json!({});
    assert_eq!(
        c.before_tool(call(&a)),
        ToolDecision::Deny("no from b".into())
    );
    assert_eq!(entries(&l).len(), 2);
}

#[test]
fn a_patch_is_what_the_next_hook_sees_and_the_last_patch_is_returned() {
    let l = log();
    let mut first = Probe::new("a", &l);
    first.patch = Some(json!({"p": "a"}));
    let mut second = Probe::new("b", &l);
    second.patch = Some(json!({"p": "b"}));
    let mut c = HookChain::new()
        .with(first)
        .with(second)
        .with(Probe::new("c", &l));
    let a = json!({"p": "model"});
    assert_eq!(
        c.before_tool(call(&a)),
        ToolDecision::Patch(json!({"p": "b"}))
    );
    assert_eq!(
        entries(&l),
        vec![
            r#"a:tool{"p":"model"}"#,
            r#"b:tool{"p":"a"}"#,
            r#"c:tool{"p":"b"}"#
        ]
    );
}

#[test]
fn a_deny_after_a_patch_denies() {
    let l = log();
    let mut first = Probe::new("a", &l);
    first.patch = Some(json!({"p": "a"}));
    let mut second = Probe::new("b", &l);
    second.deny = Some("no");
    let mut c = HookChain::new().with(first).with(second);
    assert_eq!(
        c.before_tool(call(&json!({}))),
        ToolDecision::Deny("no".into())
    );
}

#[test]
fn the_first_model_stop_wins_and_later_hooks_are_not_asked() {
    let l = log();
    let mut first = Probe::new("a", &l);
    first.stop = Some("enough");
    let mut c = HookChain::new().with(first).with(Probe::new("b", &l));
    assert_eq!(c.before_model(3), ModelDecision::Stop("enough".into()));
    assert_eq!(entries(&l), vec!["a:model3"]);
}

#[test]
fn every_hook_before_a_continue_is_asked_in_order() {
    let l = log();
    let mut c = HookChain::new()
        .with(Probe::new("a", &l))
        .with(Probe::new("b", &l));
    assert_eq!(c.before_model(1), ModelDecision::Continue);
    assert_eq!(entries(&l), vec!["a:model1", "b:model1"]);
}

#[test]
fn a_rewrite_is_what_the_next_hook_sees_and_the_last_rewrite_is_returned() {
    let l = log();
    let mut first = Probe::new("a", &l);
    first.rewrite = Some("from a");
    let mut third = Probe::new("c", &l);
    third.rewrite = Some("from c");
    let mut c = HookChain::new()
        .with(first)
        .with(Probe::new("b", &l))
        .with(third);
    let a = json!({});
    assert_eq!(
        c.after_tool(call(&a), &ToolOutcome::ok("raw")),
        Some(ToolOutcome::ok("from c"))
    );
    assert_eq!(
        entries(&l),
        vec!["a:after:raw", "b:after:from a", "c:after:from a"]
    );
}

#[test]
fn no_rewrite_by_any_hook_keeps_the_outcome() {
    let l = log();
    let mut c = HookChain::new().with(Probe::new("a", &l));
    assert_eq!(
        c.after_tool(call(&json!({})), &ToolOutcome::ok("raw")),
        None
    );
}

#[test]
fn every_hook_is_told_of_a_stop_in_order() {
    let l = log();
    let mut c = HookChain::new()
        .with(Probe::new("a", &l))
        .with(Probe::new("b", &l));
    c.on_stop(&StopReason::Soft);
    assert_eq!(entries(&l), vec!["a:stop:Soft", "b:stop:Soft"]);
}
