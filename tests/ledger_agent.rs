// SPDX-License-Identifier: MIT OR Apache-2.0
//! `LedgerLine::agent`: which sub-agent's write-back a line belongs to.

use agent_loop::{AgentLedger, Ledger, LedgerLine, MemoryLedger};

fn line(outcome: &str, agent: Option<&str>) -> LedgerLine {
    LedgerLine {
        event: "writeback.set".into(),
        set_hash: "h".into(),
        path: None,
        outcome: outcome.into(),
        agent: agent.map(str::to_string),
    }
}

#[test]
fn a_line_written_before_the_field_existed_still_reads_and_has_no_agent() {
    let old = r#"{"event":"writeback.set","set_hash":"h","path":null,"outcome":"applied"}"#;
    let l: LedgerLine = serde_json::from_str(old).unwrap();
    assert_eq!(l.agent, None);
    assert_eq!(l.outcome, "applied");
}

#[test]
fn a_line_with_no_agent_serialises_without_the_key_and_one_with_an_agent_has_it() {
    let none = serde_json::to_string(&line("applied", None)).unwrap();
    assert!(!none.contains("agent"), "{none}");
    let some = serde_json::to_string(&line("applied", Some("p/c1"))).unwrap();
    assert!(some.contains(r#""agent":"p/c1""#), "{some}");
    let back: LedgerLine = serde_json::from_str(&some).unwrap();
    assert_eq!(back.agent.as_deref(), Some("p/c1"));
}

#[test]
fn the_agent_ledger_stamps_every_line_with_its_agent_and_passes_the_rest_through() {
    let mut l = AgentLedger::new("p/c1", MemoryLedger::default());
    l.record(line("approved", None)).unwrap();
    l.record(line("applied", None)).unwrap();
    let lines = l.into_inner().lines;
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|x| x.agent.as_deref() == Some("p/c1")));
    assert_eq!(lines[0].outcome, "approved");
    assert_eq!(lines[1].outcome, "applied");
    assert_eq!(lines[1].set_hash, "h");
}

#[test]
fn a_line_that_already_names_an_agent_keeps_it() {
    let mut l = AgentLedger::new("p/c1", MemoryLedger::default());
    l.record(line("applied", Some("p/c1/n1"))).unwrap();
    assert_eq!(
        l.into_inner().lines[0].agent.as_deref(),
        Some("p/c1/n1"),
        "a grandchild's line is not renamed by its parent's ledger"
    );
}

#[test]
fn two_agents_over_one_ledger_leave_lines_that_tell_them_apart() {
    use std::sync::{Arc, Mutex};
    struct Shared(Arc<Mutex<Vec<LedgerLine>>>);
    impl Ledger for Shared {
        fn record(&mut self, l: LedgerLine) -> Result<(), agent_loop::LedgerError> {
            self.0.lock().unwrap().push(l);
            Ok(())
        }
    }
    let all = Arc::new(Mutex::new(Vec::new()));
    let mut a = AgentLedger::new("p/a", Shared(all.clone()));
    let mut b = AgentLedger::new("p/b", Shared(all.clone()));
    a.record(line("applied", None)).unwrap();
    b.record(line("denied", None)).unwrap();
    let got = all.lock().unwrap();
    let agents: Vec<_> = got.iter().map(|x| x.agent.clone().unwrap()).collect();
    assert_eq!(agents, ["p/a", "p/b"]);
}

#[test]
fn an_inner_ledger_error_comes_back_unchanged() {
    struct Bad;
    impl Ledger for Bad {
        fn record(&mut self, _: LedgerLine) -> Result<(), agent_loop::LedgerError> {
            Err(agent_loop::LedgerError("disk full".into()))
        }
    }
    let mut l = AgentLedger::new("p/c1", Bad);
    let e = l.record(line("approved", None)).unwrap_err();
    assert!(e.to_string().contains("disk full"), "{e}");
}
