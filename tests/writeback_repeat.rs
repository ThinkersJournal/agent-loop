// SPDX-License-Identifier: MIT OR Apache-2.0
//! A recorded write-back does not send the same change set to the real tree twice in one record session (`docs/SUBAGENTS.md` 3b).
//! It reads the session's records before it asks the person: a set already recorded as applied, a set with an intent that never
//! finished, and records that cannot be read all refuse, and nothing is written.
use std::collections::{BTreeMap, BTreeSet};

use agent_loop::{
    Approver, ChangeSet, Decision, Listing, Manifest, MemoryBlobs, MemoryLedger, MemoryRecords,
    RealTree, Records, RecordsError, WorkCopy, WorkspaceMode, WorkspaceRecord, WriteBack,
    WritePolicy, diff, write_back_recorded,
};

const M: WorkspaceMode = WorkspaceMode::CopyBack;

#[derive(Clone, PartialEq, Debug)]
struct Tree(BTreeMap<String, Vec<u8>>);
impl Tree {
    fn of(files: &[(&str, &str)]) -> Self {
        Self(
            files
                .iter()
                .map(|(p, c)| (p.to_string(), c.as_bytes().to_vec()))
                .collect(),
        )
    }
    fn manifest(&self) -> Manifest {
        Manifest::from_files(self.0.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
    }
}
impl RealTree for Tree {
    fn hash_of(&self, p: &str) -> Option<String> {
        self.0.get(p).map(|b| agent_loop::hash_bytes(b))
    }
    fn write(&mut self, p: &str, b: &[u8]) -> Result<(), String> {
        self.0.insert(p.to_string(), b.to_vec());
        Ok(())
    }
    fn remove(&mut self, p: &str) -> Result<(), String> {
        self.0.remove(p);
        Ok(())
    }
}
impl WorkCopy for Tree {
    fn read(&self, p: &str) -> Option<Vec<u8>> {
        self.0.get(p).cloned()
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
struct No;
impl Approver for No {
    fn ask(&mut self, _: &ChangeSet, _: &str) -> Decision {
        Decision::Deny
    }
}
/// Fails the test if the person is asked: a refusal from the records comes before the question.
struct NeverAsked;
impl Approver for NeverAsked {
    fn ask(&mut self, _: &ChangeSet, _: &str) -> Decision {
        panic!("the person was asked about a set the records already refuse");
    }
}

fn records() -> MemoryRecords {
    MemoryRecords::new(MemoryBlobs::new())
}

/// One write-back of `base` -> `work` over a fresh copy of `real`; returns the outcome and what the real tree holds after.
fn attempt(
    r: &dyn Records,
    base: &Tree,
    work: &Tree,
    approver: &mut impl Approver,
) -> (WriteBack, Tree) {
    let mut real = base.clone();
    let out = write_back_recorded(
        r,
        "s",
        M,
        WritePolicy::Ask,
        &base.manifest(),
        &work.manifest(),
        work,
        &mut real,
        approver,
        &mut MemoryLedger::default(),
    );
    (out.outcome, real)
}

fn trees() -> (Tree, Tree) {
    (
        Tree::of(&[("a.rs", "1")]),
        Tree::of(&[("a.rs", "2"), ("b.rs", "new")]),
    )
}

#[test]
fn a_set_recorded_as_applied_is_refused_the_second_time_and_the_real_tree_is_untouched() {
    let (base, work) = trees();
    let r = records();
    let (first, after_first) = attempt(&r, &base, &work, &mut Yes);
    // The control: the first call applied, so the refusal below is the records' doing and not a tree that could not take it.
    assert!(matches!(first, WriteBack::Applied { .. }), "{first:?}");
    assert_eq!(after_first, work);
    let (second, after_second) = attempt(&r, &base, &work, &mut NeverAsked);
    assert_eq!(second, WriteBack::Refused("this set was already applied"));
    assert_eq!(after_second, base, "a fresh real tree must stay as it was");
}

#[test]
fn a_set_with_an_intent_that_never_finished_is_refused_and_stays_unfinished() {
    let (base, work) = trees();
    let r = records();
    let set_hash = diff(&base.manifest(), &work.manifest()).hash();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: set_hash.clone(),
            paths: vec!["a.rs".into(), "b.rs".into()],
        },
    )
    .unwrap();
    let (out, after) = attempt(&r, &base, &work, &mut NeverAsked);
    assert_eq!(
        out,
        WriteBack::Refused(
            "an earlier write-back of this set did not finish; a person must check the real tree"
        )
    );
    assert_eq!(after, base);
    // Refusing must not write a `done` that would settle the intent.
    let facts = r.resume_facts("s").unwrap();
    assert!(facts.done.is_empty(), "{:?}", facts.done);
    assert!(facts.unfinished.is_some());
}

/// A log whose listing is damaged or unreadable.
struct Broken(Result<Listing, ()>);
impl Records for Broken {
    fn append(&self, _: &str, _: &str) -> Result<u64, RecordsError> {
        panic!("nothing may be appended when the records cannot be trusted");
    }
    fn list(&self, _: &str) -> Result<Listing, RecordsError> {
        self.0
            .clone()
            .map_err(|()| RecordsError::Backend("unreadable".into()))
    }
}

#[test]
fn a_damaged_record_refuses() {
    let (base, work) = trees();
    let listing = Listing {
        torn: vec![1],
        ..Listing::default()
    };
    let (out, after) = attempt(&Broken(Ok(listing)), &base, &work, &mut NeverAsked);
    assert!(
        matches!(out, WriteBack::Refused(why) if why.contains("records")),
        "{out:?}"
    );
    assert_eq!(after, base);
}

#[test]
fn records_that_cannot_be_read_refuse() {
    let (base, work) = trees();
    let (out, after) = attempt(&Broken(Err(())), &base, &work, &mut NeverAsked);
    assert!(
        matches!(out, WriteBack::Refused(why) if why.contains("records")),
        "{out:?}"
    );
    assert_eq!(after, base);
}

#[test]
fn a_different_set_under_the_same_session_still_applies() {
    let (base, work) = trees();
    let r = records();
    let (first, _) = attempt(&r, &base, &work, &mut Yes);
    assert!(matches!(first, WriteBack::Applied { .. }), "{first:?}");
    let other = Tree::of(&[("a.rs", "3")]);
    let (second, after) = attempt(&r, &base, &other, &mut Yes);
    assert!(matches!(second, WriteBack::Applied { .. }), "{second:?}");
    assert_eq!(after, other);
}

#[test]
fn a_set_the_person_denied_can_be_proposed_again() {
    let (base, work) = trees();
    let r = records();
    let (first, _) = attempt(&r, &base, &work, &mut No);
    assert!(matches!(first, WriteBack::Denied { .. }), "{first:?}");
    let (second, after) = attempt(&r, &base, &work, &mut Yes);
    assert!(matches!(second, WriteBack::Applied { .. }), "{second:?}");
    assert_eq!(after, work);
}

#[test]
fn an_unfinished_intent_is_still_remembered_after_another_set_was_written_and_finished() {
    let (base, work) = trees();
    let r = records();
    let set_hash = diff(&base.manifest(), &work.manifest()).hash();
    // The set under test started and never finished; then a different set started and finished.
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: set_hash.clone(),
            paths: vec!["a.rs".into(), "b.rs".into()],
        },
    )
    .unwrap();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: "another-set".into(),
            paths: vec!["c.rs".into()],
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
    let (out, after) = attempt(&r, &base, &work, &mut NeverAsked);
    assert_eq!(
        out,
        WriteBack::Refused(
            "an earlier write-back of this set did not finish; a person must check the real tree"
        )
    );
    assert_eq!(after, base);
}

/// Like `attempt`, but also returns the ledger the call wrote.
fn attempt_ledgered(
    r: &dyn Records,
    base: &Tree,
    work: &Tree,
    approver: &mut impl Approver,
) -> (WriteBack, MemoryLedger) {
    let mut real = base.clone();
    let mut ledger = MemoryLedger::default();
    let out = write_back_recorded(
        r,
        "s",
        M,
        WritePolicy::Ask,
        &base.manifest(),
        &work.manifest(),
        work,
        &mut real,
        approver,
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
fn a_refusal_over_an_applied_set_is_audited_by_name_and_writes_no_record() {
    let (base, work) = trees();
    let r = records();
    let (first, _) = attempt(&r, &base, &work, &mut Yes);
    assert!(matches!(first, WriteBack::Applied { .. }), "{first:?}");
    let before = r.list("s").unwrap().records.len();
    let (out, ledger) = attempt_ledgered(&r, &base, &work, &mut NeverAsked);
    assert_eq!(out, WriteBack::Refused("this set was already applied"));
    assert_eq!(only_refusal(&ledger), "repeat-applied");
    assert_eq!(r.list("s").unwrap().records.len(), before);
}

#[test]
fn a_set_recorded_as_recovered_to_applied_counts_as_applied() {
    let (base, work) = trees();
    let r = records();
    let set_hash = diff(&base.manifest(), &work.manifest()).hash();
    r.append_record(
        "s",
        &WorkspaceRecord::Done {
            set_hash,
            outcome: "applied-recovered".into(),
            approved: vec![],
        },
    )
    .unwrap();
    let (out, _) = attempt_ledgered(&r, &base, &work, &mut NeverAsked);
    assert_eq!(out, WriteBack::Refused("this set was already applied"));
}

#[test]
fn a_refusal_over_an_unfinished_set_is_audited_by_name_and_writes_no_record() {
    let (base, work) = trees();
    let r = records();
    let set_hash = diff(&base.manifest(), &work.manifest()).hash();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash,
            paths: vec!["a.rs".into(), "b.rs".into()],
        },
    )
    .unwrap();
    let before = r.list("s").unwrap().records.len();
    let (_, ledger) = attempt_ledgered(&r, &base, &work, &mut NeverAsked);
    assert_eq!(only_refusal(&ledger), "repeat-unfinished");
    assert_eq!(r.list("s").unwrap().records.len(), before);
}

#[test]
fn refusals_over_damaged_and_unreadable_records_are_audited_by_name() {
    let (base, work) = trees();
    let damaged = Broken(Ok(Listing {
        torn: vec![1],
        ..Listing::default()
    }));
    let (_, ledger) = attempt_ledgered(&damaged, &base, &work, &mut NeverAsked);
    assert_eq!(only_refusal(&ledger), "records-damaged");
    let (_, ledger) = attempt_ledgered(&Broken(Err(())), &base, &work, &mut NeverAsked);
    assert_eq!(only_refusal(&ledger), "records-unreadable");
}
