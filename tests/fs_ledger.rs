// SPDX-License-Identifier: MIT OR Apache-2.0
//! `FsLedger`: one JSON line per audit line, appended, and a line that cannot be written is an error (so a write-back refuses to apply).
use agent_loop::{FsLedger, Ledger, LedgerLine};

fn line(n: u32) -> LedgerLine {
    LedgerLine {
        event: "writeback.set".into(),
        set_hash: format!("h{n}"),
        path: if n.is_multiple_of(2) {
            Some(format!("p{n}.rs"))
        } else {
            None
        },
        outcome: "approved".into(),
        agent: None,
    }
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("agent-loop-fsledger-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn each_record_is_one_json_line_that_reads_back() {
    let d = temp("lines");
    let path = d.join("ledger.jsonl");
    let mut l = FsLedger::open(&path).unwrap();
    for n in 0..3 {
        l.record(line(n)).unwrap();
    }
    drop(l);
    let text = std::fs::read_to_string(&path).unwrap();
    let back: Vec<LedgerLine> = text
        .lines()
        .map(|t| serde_json::from_str(t).unwrap())
        .collect();
    assert_eq!(back, [line(0), line(1), line(2)]);
    assert_eq!(text.lines().count(), 3, "one line per record");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn reopening_appends_and_does_not_truncate() {
    let d = temp("append");
    let path = d.join("ledger.jsonl");
    FsLedger::open(&path).unwrap().record(line(1)).unwrap();
    FsLedger::open(&path).unwrap().record(line(2)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn opening_in_a_missing_directory_is_an_error() {
    let d = temp("missing");
    assert!(FsLedger::open(d.join("no-such-dir").join("ledger.jsonl")).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

/// A file that cannot take a write: `/dev/full` answers every write with "no space left on device". Linux only.
#[cfg(target_os = "linux")]
mod dev_full {
    use std::collections::{BTreeMap, BTreeSet};

    use agent_loop::{
        Approver, ChangeSet, Decision, FsLedger, Manifest, RealTree, WorkCopy, WorkspaceMode,
        WriteBack, WritePolicy, write_back,
    };

    #[derive(Clone)]
    struct Tree(BTreeMap<String, Vec<u8>>);
    impl Tree {
        fn manifest(&self) -> Manifest {
            Manifest::from_files(self.0.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
        }
    }
    impl RealTree for Tree {
        fn hash_of(&self, p: &str) -> Option<String> {
            self.0.get(p).map(|b| agent_loop::hash_bytes(b))
        }
        fn write(&mut self, p: &str, b: &[u8]) -> Result<(), String> {
            self.0.insert(p.into(), b.to_vec());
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

    #[test]
    fn a_ledger_file_that_cannot_be_written_stops_the_apply() {
        let base = Tree(BTreeMap::from([("a.rs".to_string(), b"1".to_vec())]));
        let work = Tree(BTreeMap::from([("a.rs".to_string(), b"2".to_vec())]));
        let mut real = base.clone();
        let mut led = FsLedger::open("/dev/full").unwrap();
        let out = write_back(
            WorkspaceMode::CopyBack,
            WritePolicy::Ask,
            &base.manifest(),
            &work.manifest(),
            &work,
            &mut real,
            &mut Yes,
            &mut led,
        );
        assert!(matches!(out, WriteBack::Refused(_)), "{out:?}");
        assert_eq!(real.manifest(), base.manifest(), "nothing was written");
    }
}
