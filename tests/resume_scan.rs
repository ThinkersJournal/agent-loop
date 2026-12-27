// SPDX-License-Identifier: MIT OR Apache-2.0
//! `check_resume` looks at every set whose write-back never finished, not only the last intent in the records.
use std::collections::BTreeMap;

use agent_loop::{
    Manifest, MemoryBlobs, MemoryRecords, RealTree, Records, Recovery, WorkspaceRecord,
    check_resume, diff,
};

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

#[test]
fn an_earlier_unfinished_set_is_seen_after_another_set_started_and_finished() {
    let base = Tree::of(&[("a.rs", "1")]);
    let work = Tree::of(&[("a.rs", "2")]);
    let a = diff(&base.manifest(), &work.manifest()).hash();
    let r = MemoryRecords::new(MemoryBlobs::new());
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: a.clone(),
            paths: vec!["a.rs".into()],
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
    let rep = check_resume(&r, "s", &base.manifest(), &work.manifest(), &base).unwrap();
    eprintln!("TWO recovery={:?} notes={:?}", rep.recovery, rep.notes);
    assert_ne!(
        rep.recovery,
        Recovery::NothingPending,
        "an unfinished set was not reported"
    );
}

#[test]
fn a_single_unfinished_set_is_seen() {
    let base = Tree::of(&[("a.rs", "1")]);
    let work = Tree::of(&[("a.rs", "2")]);
    let a = diff(&base.manifest(), &work.manifest()).hash();
    let r = MemoryRecords::new(MemoryBlobs::new());
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: a,
            paths: vec!["a.rs".into()],
        },
    )
    .unwrap();
    let rep = check_resume(&r, "s", &base.manifest(), &work.manifest(), &base).unwrap();
    eprintln!("CONTROL recovery={:?}", rep.recovery);
    assert_eq!(rep.recovery, Recovery::NotApplied);
}

#[test]
fn two_unfinished_sets_are_settled_one_at_a_time_and_the_second_is_said_to_remain() {
    let base = Tree::of(&[("a.rs", "1"), ("b.rs", "1")]);
    let work_a = Tree::of(&[("a.rs", "2"), ("b.rs", "1")]);
    let work_b = Tree::of(&[("a.rs", "1"), ("b.rs", "2")]);
    let a = diff(&base.manifest(), &work_a.manifest()).hash();
    let b = diff(&base.manifest(), &work_b.manifest()).hash();
    let r = MemoryRecords::new(MemoryBlobs::new());
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: a,
            paths: vec!["a.rs".into()],
        },
    )
    .unwrap();
    r.append_record(
        "s",
        &WorkspaceRecord::Intent {
            set_hash: b,
            paths: vec!["b.rs".into()],
        },
    )
    .unwrap();
    // The later set is judged first (against its own working copy) and recorded; the earlier one is still open and is said so.
    let rep = check_resume(&r, "s", &base.manifest(), &work_b.manifest(), &base).unwrap();
    assert_eq!(rep.recovery, Recovery::NotApplied);
    assert!(rep.facts.unfinished.is_some());
    assert!(
        rep.notes.iter().any(|n| n.contains("still unfinished")),
        "{:?}",
        rep.notes
    );
    // Then the earlier one.
    let rep = check_resume(&r, "s", &base.manifest(), &work_a.manifest(), &base).unwrap();
    assert_eq!(rep.recovery, Recovery::NotApplied);
    assert!(rep.facts.unfinished.is_none());
}
