// SPDX-License-Identifier: MIT OR Apache-2.0
//! Through an AntSpawn session, a recorded write-back does not send `apply` for a set its records already show as applied, or as
//! begun and never finished, and it does not go on over damaged records (`docs/SUBAGENTS.md` 3b). A scripted fake counts the `apply`
//! lines sent; replies are written from AntSpawn's `docs/SESSION-PLAN.md`, not captured from a real run.
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

use agent_loop::{
    AntSpawnSession, Approver, ChangeSet, Decision, Lines, Listing, MemoryBlobs, MemoryLedger,
    MemoryRecords, Records, RecordsError, StagedFile, WorkspaceMode, WorkspaceRecord, WriteBack,
    WritePolicy, staged_set_hash, write_back_staged_recorded,
};

const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const S: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

struct Fake {
    replies: VecDeque<String>,
    applies: Arc<Mutex<usize>>,
}
impl Lines for Fake {
    fn send(&mut self, line: &str) -> Result<(), String> {
        if line.contains(r#""op":"apply""#) {
            *self.applies.lock().unwrap() += 1;
        }
        Ok(())
    }
    fn recv(&mut self) -> Result<Option<String>, String> {
        Ok(self.replies.pop_front())
    }
}

struct Yes;
impl Approver for Yes {
    fn ask(&mut self, _: &ChangeSet, _: &str) -> Decision {
        Decision::Approve {
            approved: BTreeSet::new(),
        }
    }
}
struct NeverAsked;
impl Approver for NeverAsked {
    fn ask(&mut self, _: &ChangeSet, _: &str) -> Decision {
        panic!("the person was asked about a set the records already refuse");
    }
}

fn set_hash() -> String {
    let f = [StagedFile {
        path: "src/new.rs".into(),
        size: 3,
        sha256: S.into(),
    }];
    staged_set_hash(&f, &[], &[])
}

fn replies() -> Vec<String> {
    let h = set_hash();
    vec![
        format!(
            r#"{{"op":"changes","id":1,"added":[{{"path":"src/new.rs","size":3,"sha256":"{S}"}}],"modified":[],"deleted":[],"later_step":[],"refused":[],"set_hash":"{h}"}}"#
        ),
        format!(
            r#"{{"op":"applied","id":2,"set_hash":"{H}","applied":["src/new.rs"],"refused":[],"conflicts":[]}}"#
        ),
    ]
}

/// One recorded write-back over a fresh fake session; returns the outcome and how many `apply` lines it sent.
fn attempt(r: &dyn Records, approver: &mut impl Approver) -> (WriteBack, usize) {
    let applies = Arc::new(Mutex::new(0));
    let fake = Fake {
        replies: replies().into(),
        applies: applies.clone(),
    };
    let mut session = AntSpawnSession::new(fake, WorkspaceMode::CopyBack);
    let out = write_back_staged_recorded(
        r,
        "s",
        &mut session,
        WritePolicy::Ask,
        approver,
        &mut MemoryLedger::default(),
    );
    let n = *applies.lock().unwrap();
    (out.outcome, n)
}

fn records() -> MemoryRecords {
    MemoryRecords::new(MemoryBlobs::new())
}

#[test]
fn a_set_already_applied_is_refused_and_apply_is_not_sent_again() {
    let r = records();
    let (first, sent) = attempt(&r, &mut Yes);
    // The control: the first call applied and sent one `apply`, so the refusal below comes from the records.
    assert!(matches!(first, WriteBack::Applied { .. }), "{first:?}");
    assert_eq!(sent, 1);
    let (second, sent) = attempt(&r, &mut NeverAsked);
    assert_eq!(second, WriteBack::Refused("this set was already applied"));
    assert_eq!(sent, 0, "apply must not be sent twice for one set");
}

#[test]
fn a_set_with_an_unfinished_intent_is_refused_and_apply_is_not_sent() {
    let r = records();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: set_hash(),
            paths: vec!["src/new.rs".into()],
        },
    )
    .unwrap();
    let (out, sent) = attempt(&r, &mut NeverAsked);
    assert_eq!(
        out,
        WriteBack::Refused(
            "an earlier write-back of this set did not finish; a person must check the real tree"
        )
    );
    assert_eq!(sent, 0);
    assert!(r.resume_facts("s").unwrap().unfinished.is_some());
}

struct Damaged;
impl Records for Damaged {
    fn append(&self, _: &str, _: &str) -> Result<u64, RecordsError> {
        panic!("nothing may be appended when the records cannot be trusted");
    }
    fn list(&self, _: &str) -> Result<Listing, RecordsError> {
        Ok(Listing {
            torn: vec![1],
            ..Listing::default()
        })
    }
}

#[test]
fn damaged_records_refuse_and_apply_is_not_sent() {
    let (out, sent) = attempt(&Damaged, &mut NeverAsked);
    assert!(
        matches!(out, WriteBack::Refused(why) if why.contains("records")),
        "{out:?}"
    );
    assert_eq!(sent, 0);
}

#[test]
fn an_unfinished_intent_is_still_remembered_after_another_set_was_written_and_finished() {
    let r = records();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: set_hash(),
            paths: vec!["src/new.rs".into()],
        },
    )
    .unwrap();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: "another-set".into(),
            paths: vec!["other.rs".into()],
        },
    )
    .unwrap();
    r.append_record(
        "s",
        &WorkspaceRecord::Done {
            set_hash: "another-set".into(),
            outcome: "denied".into(),
            approved: vec![],
        },
    )
    .unwrap();
    let (out, sent) = attempt(&r, &mut NeverAsked);
    assert_eq!(
        out,
        WriteBack::Refused(
            "an earlier write-back of this set did not finish; a person must check the real tree"
        )
    );
    assert_eq!(sent, 0);
}

struct Unreadable;
impl Records for Unreadable {
    fn append(&self, _: &str, _: &str) -> Result<u64, RecordsError> {
        panic!("nothing may be appended when the records cannot be read");
    }
    fn list(&self, _: &str) -> Result<Listing, RecordsError> {
        Err(RecordsError::Backend("unreadable".into()))
    }
}

#[test]
fn records_that_cannot_be_read_refuse_and_apply_is_not_sent() {
    let (out, sent) = attempt(&Unreadable, &mut NeverAsked);
    assert!(
        matches!(out, WriteBack::Refused(why) if why.contains("could not be read")),
        "{out:?}"
    );
    assert_eq!(sent, 0);
}

/// One recorded write-back over a fresh fake session, returning the ledger it wrote too.
fn attempt_ledgered(r: &dyn Records) -> (WriteBack, MemoryLedger) {
    let fake = Fake {
        replies: replies().into(),
        applies: Arc::new(Mutex::new(0)),
    };
    let mut session = AntSpawnSession::new(fake, WorkspaceMode::CopyBack);
    let mut ledger = MemoryLedger::default();
    let out = write_back_staged_recorded(
        r,
        "s",
        &mut session,
        WritePolicy::Ask,
        &mut NeverAsked,
        &mut ledger,
    );
    (out.outcome, ledger)
}

fn only_refusal(ledger: &MemoryLedger) -> &str {
    assert_eq!(ledger.lines.len(), 1, "{:?}", ledger.lines);
    assert_eq!(ledger.lines[0].event, "writeback.refused");
    &ledger.lines[0].outcome
}

#[test]
fn staged_refusals_are_audited_by_name_and_write_no_record() {
    let r = records();
    let (first, _) = attempt(&r, &mut Yes);
    assert!(matches!(first, WriteBack::Applied { .. }), "{first:?}");
    let before = r.list("s").unwrap().records.len();
    let (_, ledger) = attempt_ledgered(&r);
    assert_eq!(only_refusal(&ledger), "repeat-applied");
    assert_eq!(r.list("s").unwrap().records.len(), before);

    let r = records();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: set_hash(),
            paths: vec!["src/new.rs".into()],
        },
    )
    .unwrap();
    let before = r.list("s").unwrap().records.len();
    let (_, ledger) = attempt_ledgered(&r);
    assert_eq!(only_refusal(&ledger), "repeat-unfinished");
    assert_eq!(r.list("s").unwrap().records.len(), before);

    let (_, ledger) = attempt_ledgered(&Damaged);
    assert_eq!(only_refusal(&ledger), "records-damaged");
    let (_, ledger) = attempt_ledgered(&Unreadable);
    assert_eq!(only_refusal(&ledger), "records-unreadable");
}
