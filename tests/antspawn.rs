// SPDX-License-Identifier: MIT OR Apache-2.0
//! The `spawn session` client against a scripted fake. Replies are written from AntSpawn's `docs/SESSION-PLAN.md`
//! and `src/session_cli.rs` (at `c571a8d`), not captured from a real run.

use std::collections::{BTreeSet, VecDeque};

use agent_loop::{
    AntSpawnSession, Lines, SessionError, Staged, StagedFile, WorkspaceMode, expect_opened,
    staged_set_hash,
};
use serde_json::Value;

struct Fake {
    sent: Vec<String>,
    replies: VecDeque<String>,
}

impl Fake {
    fn new(replies: &[&str]) -> Self {
        Self {
            sent: vec![],
            replies: replies.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl Lines for Fake {
    fn send(&mut self, line: &str) -> Result<(), String> {
        self.sent.push(line.to_string());
        Ok(())
    }
    fn recv(&mut self) -> Result<Option<String>, String> {
        Ok(self.replies.pop_front())
    }
}

const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn sent(s: &AntSpawnSession<Fake>) -> Vec<Value> {
    s.lines()
        .sent
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn exec_sends_the_documented_line_and_decodes_base64() {
    let mut s = AntSpawnSession::new(
        Fake::new(&[
            r#"{"op":"exec","id":1,"status":"exited","exit_code":0,"stdout":"aGk=","stderr":""}"#,
        ]),
        WorkspaceMode::CopyBack,
    );
    let r = s.exec(&["cmd".into(), "/c".into(), "dir".into()]).unwrap();
    assert_eq!(r.stdout, b"hi");
    assert_eq!(r.exit_code, Some(0));
    assert_eq!(
        sent(&s)[0],
        serde_json::json!({"op":"exec","id":1,"cmd":["cmd","/c","dir"]})
    );
}

#[test]
fn changes_parses_the_set_and_apply_sends_only_what_it_is_given() {
    let h = staged_set_hash(
        &[staged("n.txt", 3, "aa")],
        &[staged("a.txt", 1, "bb")],
        &["old.txt".into()],
    );
    let changes = format!(
        r#"{{"op":"changes","id":1,"added":[{{"path":"n.txt","size":3,"sha256":"aa"}}],"modified":[{{"path":"a.txt","size":1,"sha256":"bb"}}],"deleted":["old.txt"],"later_step":["build.rs"],"refused":[{{"path":".github/x","why":"protected"}}],"set_hash":"{h}"}}"#
    );
    let applied = format!(
        r#"{{"op":"applied","id":2,"set_hash":"{h}","applied":["n.txt","a.txt"],"refused":[],"conflicts":[]}}"#
    );
    let mut s = AntSpawnSession::new(Fake::new(&[&changes, &applied]), WorkspaceMode::CopyBack);
    let st = s.changes().unwrap();
    assert_eq!(st.added[0].path, "n.txt");
    assert_eq!(st.modified[0].size, 1);
    assert_eq!(st.deleted, ["old.txt"]);
    assert_eq!(st.later_step, ["build.rs"]);
    assert_eq!(st.refused[0].why, "protected");
    assert_eq!(st.paths().count(), 3);
    assert!(!st.is_empty());

    let r = s
        .apply(&st.set_hash, &BTreeSet::new(), &BTreeSet::new())
        .unwrap();
    assert!(r.written());
    assert_eq!(
        sent(&s)[1],
        serde_json::json!({"op":"apply","id":2,"set_hash":h,"deletes":[],"protected":[]})
    );
}

#[test]
fn apply_with_conflicts_or_refusals_is_not_written() {
    let conflict = format!(
        r#"{{"op":"applied","id":1,"set_hash":"{H}","applied":[],"refused":[],"conflicts":[{{"path":"a.txt","why":"changed"}}]}}"#
    );
    let refused = format!(
        r#"{{"op":"applied","id":2,"set_hash":"{H}","applied":[],"refused":[{{"path":"x","why":"deletes"}}],"conflicts":[]}}"#
    );
    let mut s = AntSpawnSession::new(Fake::new(&[&conflict, &refused]), WorkspaceMode::CopyBack);
    assert!(
        !s.apply(H, &BTreeSet::new(), &BTreeSet::new())
            .unwrap()
            .written()
    );
    assert!(
        !s.apply(H, &BTreeSet::new(), &BTreeSet::new())
            .unwrap()
            .written()
    );
}

#[test]
fn bind_never_sends_changes_or_apply() {
    let mut s = AntSpawnSession::new(Fake::new(&[]), WorkspaceMode::Bind);
    assert!(matches!(s.changes(), Err(SessionError::Refused(_))));
    assert!(matches!(
        s.apply(H, &BTreeSet::new(), &BTreeSet::new()),
        Err(SessionError::Refused(_))
    ));
    assert!(s.lines().sent.is_empty(), "nothing reached the child");
}

#[test]
fn an_error_reply_is_refused_and_a_wrong_id_is_a_protocol_error() {
    let mut s = AntSpawnSession::new(
        Fake::new(&[
            r#"{"op":"error","id":1,"message":"nothing staged"}"#,
            r#"{"op":"changes","id":99}"#,
        ]),
        WorkspaceMode::CopyBack,
    );
    assert_eq!(
        s.apply(H, &BTreeSet::new(), &BTreeSet::new()),
        Err(SessionError::Refused("nothing staged".into()))
    );
    assert!(matches!(s.changes(), Err(SessionError::Protocol(_))));
}

#[test]
fn a_bad_set_hash_and_an_ended_child_are_errors_not_empty_sets() {
    let mut s = AntSpawnSession::new(
        Fake::new(&[
            r#"{"op":"changes","id":1,"added":[],"modified":[],"deleted":[],"set_hash":"zz"}"#,
        ]),
        WorkspaceMode::CopyBack,
    );
    assert!(matches!(s.changes(), Err(SessionError::Protocol(_))));
    // the fake is now out of replies: the child "exited"
    assert!(matches!(
        s.exec(&["x".into()]),
        Err(SessionError::Transport(_))
    ));
}

#[test]
fn close_is_idempotent_and_ends_further_calls() {
    let mut s = AntSpawnSession::new(Fake::new(&[r#"{"op":"closed"}"#]), WorkspaceMode::CopyBack);
    s.close().unwrap();
    s.close().unwrap();
    assert_eq!(s.lines().sent.len(), 1, "the second close sent nothing");
    assert_eq!(
        sent(&s)[0],
        serde_json::json!({"op":"close"}),
        "AntSpawn refuses any other field on close"
    );
    assert!(matches!(s.changes(), Err(SessionError::Protocol(_))));
}

fn staged(path: &str, size: u64, sha256: &str) -> StagedFile {
    StagedFile {
        path: path.into(),
        size,
        sha256: sha256.into(),
    }
}

/// The vectors AntSpawn pins in `set_hash_is_the_documented_byte_format`.
#[test]
fn set_hash_matches_antspawns_pinned_vectors() {
    assert_eq!(
        staged_set_hash(&[staged("a", 1, "00")], &[], &["b".into()]),
        "623fae20032d5eb13814a671438750f2c38e653e15c63464d51c204339597e6b"
    );
    assert_eq!(
        staged_set_hash(&[], &[], &[]),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn a_list_that_does_not_match_its_set_hash_is_refused() {
    let h = staged_set_hash(&[staged("a", 1, "00")], &[], &[]);
    let reply = format!(
        r#"{{"op":"changes","id":1,"added":[{{"path":"other","size":1,"sha256":"00"}}],"modified":[],"deleted":[],"later_step":[],"refused":[],"set_hash":"{h}"}}"#
    );
    let mut s = AntSpawnSession::new(Fake::new(&[&reply]), WorkspaceMode::CopyBack);
    assert!(matches!(s.changes(), Err(SessionError::Protocol(m)) if m.contains("does not name")));
}

#[test]
fn an_applied_reply_without_its_lists_is_not_read_as_written() {
    let reply = format!(r#"{{"op":"applied","id":1,"set_hash":"{H}","applied":[]}}"#);
    let mut s = AntSpawnSession::new(Fake::new(&[&reply]), WorkspaceMode::CopyBack);
    assert!(matches!(
        s.apply(H, &BTreeSet::new(), &BTreeSet::new()),
        Err(SessionError::Protocol(_))
    ));
}

#[test]
fn an_error_without_an_id_is_a_refusal_with_its_message() {
    let mut s = AntSpawnSession::new(
        Fake::new(&[r#"{"op":"error","message":"not a session request: x"}"#]),
        WorkspaceMode::CopyBack,
    );
    assert_eq!(
        s.exec(&["x".into()]),
        Err(SessionError::Refused("not a session request: x".into()))
    );
}

#[test]
fn the_opened_line_must_name_the_mode_asked_for() {
    let opened = r#"{"op":"opened","workspace":"copy-back","root":"C:\\p"}"#;
    assert_eq!(
        expect_opened(&mut Fake::new(&[opened]), WorkspaceMode::CopyBack),
        Ok(())
    );
    assert!(matches!(
        expect_opened(&mut Fake::new(&[opened]), WorkspaceMode::Bind),
        Err(SessionError::Protocol(_))
    ));
    assert!(matches!(
        expect_opened(&mut Fake::new(&[]), WorkspaceMode::Bind),
        Err(SessionError::Transport(_))
    ));
}

#[test]
fn the_opened_line_may_spell_copy_back_either_way() {
    for w in ["copy-back", "copy"] {
        let opened = format!(r#"{{"op":"opened","workspace":"{w}","root":"C:\\p"}}"#);
        assert_eq!(
            expect_opened(&mut Fake::new(&[&opened]), WorkspaceMode::CopyBack),
            Ok(())
        );
        assert!(matches!(
            expect_opened(&mut Fake::new(&[&opened]), WorkspaceMode::Bind),
            Err(SessionError::Protocol(_))
        ));
    }
}

#[test]
fn exec_in_sends_a_cwd_only_when_given_and_surfaces_a_refusal() {
    // The fake does not apply AntSpawn's relative-path rule; it shows what is sent and that an
    // error reply comes back as an error.
    let mut s = AntSpawnSession::new(
        Fake::new(&[
            r#"{"op":"exec","id":1,"status":"exited","exit_code":0,"stdout":"","stderr":""}"#,
            r#"{"op":"error","id":2,"message":"cwd must be relative"}"#,
        ]),
        WorkspaceMode::CopyBack,
    );
    s.exec_in(&["x".into()], Some("sub/dir")).unwrap();
    assert_eq!(
        s.exec_in(&["x".into()], Some("C:\\")),
        Err(SessionError::Refused("cwd must be relative".into()))
    );
    let sent = sent(&s);
    assert_eq!(sent[0]["cwd"], "sub/dir");
    assert_eq!(sent[1]["cwd"], "C:\\");
}

/// A fake that applies AntSpawn's `cwd` rule as relayed by pm-ants (antspawn source 7b914af, not
/// re-run): relative to the session workspace only; absolute paths, drive letters and `..` are
/// refused with an error reply. Not a real session.
struct RuleFake {
    sent: Vec<String>,
    reply: Option<String>,
}

fn cwd_allowed(cwd: &str) -> bool {
    let p = cwd.replace('\\', "/");
    // Refused by AntSpawn: empty, absolute, any colon, `..` anywhere.
    !(p.is_empty() || p.starts_with('/') || p.contains(':') || p.split('/').any(|c| c == ".."))
}

impl Lines for RuleFake {
    fn send(&mut self, line: &str) -> Result<(), String> {
        self.sent.push(line.to_string());
        let v: Value = serde_json::from_str(line).unwrap();
        let id = v["id"].as_u64().unwrap();
        self.reply = Some(match v["cwd"].as_str() {
            Some(c) if !cwd_allowed(c) => format!(
                r#"{{"op":"error","id":{id},"message":"exec: cwd `x` must be relative to the workspace"}}"#
            ),
            _ => format!(
                r#"{{"op":"exec","id":{id},"status":"exited","exit_code":0,"stdout":"","stderr":""}}"#
            ),
        });
        Ok(())
    }
    fn recv(&mut self) -> Result<Option<String>, String> {
        Ok(self.reply.take())
    }
}

#[test]
fn exec_in_surfaces_a_refused_cwd_and_does_not_retry_without_it() {
    for bad in [
        "",
        "/etc",
        "\\Windows",
        "C:\\Windows",
        "c:/x",
        "..",
        "a/../../b",
        "\\\\srv\\share",
    ] {
        let mut s = AntSpawnSession::new(
            RuleFake {
                sent: vec![],
                reply: None,
            },
            WorkspaceMode::CopyBack,
        );
        assert_eq!(
            s.exec_in(&["x".into()], Some(bad)),
            Err(SessionError::Refused(
                "exec: cwd `x` must be relative to the workspace".into()
            )),
            "{bad}"
        );
        // One request, still carrying the refused cwd: not swallowed, not retried as no-cwd.
        assert_eq!(s.lines().sent.len(), 1, "{bad}");
        assert!(s.lines().sent[0].contains("\"cwd\""), "{bad}");
    }
    // Positive control: the same fake accepts relative paths and no cwd.
    let mut s = AntSpawnSession::new(
        RuleFake {
            sent: vec![],
            reply: None,
        },
        WorkspaceMode::CopyBack,
    );
    assert!(s.exec_in(&["x".into()], Some("sub/dir")).is_ok());
    assert!(s.exec_in(&["x".into()], None).is_ok());
    assert!(s.exec(&["x".into()]).is_ok());
}

#[test]
fn a_session_error_says_which_kind_it_is() {
    assert_eq!(
        SessionError::Transport("pipe".into()).to_string(),
        "spawn session transport: pipe"
    );
    assert_eq!(
        SessionError::Refused("no".into()).to_string(),
        "spawn session refused: no"
    );
    assert_eq!(
        SessionError::Protocol("odd".into()).to_string(),
        "spawn session protocol: odd"
    );
}

#[test]
fn a_staged_set_is_empty_only_when_it_adds_modifies_and_deletes_nothing() {
    let file = StagedFile {
        path: "a".into(),
        size: 1,
        sha256: H.into(),
    };
    let none = Staged {
        added: vec![],
        modified: vec![],
        deleted: vec![],
        later_step: vec!["x".into()],
        refused: vec![],
        set_hash: H.into(),
    };
    assert!(none.is_empty(), "later_step and refused do not count");
    for staged in [
        Staged {
            added: vec![file.clone()],
            ..none.clone()
        },
        Staged {
            modified: vec![file.clone()],
            ..none.clone()
        },
        Staged {
            deleted: vec!["d".into()],
            ..none.clone()
        },
    ] {
        assert!(!staged.is_empty(), "{staged:?}");
    }
}

#[test]
fn a_reply_with_the_wrong_id_or_no_id_is_a_protocol_error_unless_it_is_an_unparseable_line_error() {
    // An error that names another request's id is not ours.
    let mut s = AntSpawnSession::new(
        Fake::new(&[r#"{"op":"error","id":99,"message":"x"}"#]),
        WorkspaceMode::CopyBack,
    );
    assert!(matches!(
        s.exec(&["x".into()]),
        Err(SessionError::Protocol(m)) if m.contains("is not the request id")
    ));
    // A non-error reply without an id is not ours either.
    let mut s = AntSpawnSession::new(
        Fake::new(&[r#"{"op":"exec","status":"exited","exit_code":0,"stdout":"","stderr":""}"#]),
        WorkspaceMode::CopyBack,
    );
    assert!(matches!(
        s.exec(&["x".into()]),
        Err(SessionError::Protocol(m)) if m.contains("is not the request id")
    ));
}

#[test]
fn a_reply_to_the_wrong_operation_is_refused() {
    let mut s = AntSpawnSession::new(
        Fake::new(&[r#"{"op":"closed","id":1}"#]),
        WorkspaceMode::CopyBack,
    );
    assert!(matches!(
        s.exec(&["x".into()]),
        Err(SessionError::Protocol(m)) if m.contains("expected op `exec`")
    ));
}

#[test]
fn a_set_hash_that_is_not_64_hex_digits_is_refused_for_that_reason() {
    for bad in [
        "g".repeat(64),
        "ab".to_string(),
        format!("{}z", "a".repeat(63)),
    ] {
        let reply = format!(
            r#"{{"op":"changes","id":1,"set_hash":"{bad}","added":[],"modified":[],"deleted":[],"later_step":[],"refused":[]}}"#
        );
        let mut s = AntSpawnSession::new(Fake::new(&[&reply]), WorkspaceMode::CopyBack);
        assert!(
            matches!(s.changes(), Err(SessionError::Protocol(m)) if m.contains("is not 64 hex digits")),
            "{bad}"
        );
    }
}

#[test]
fn opening_a_session_with_a_spawn_that_does_not_exist_is_unmet() {
    use agent_loop::{AntSpawnSandbox, Sandbox, SandboxError, Workspace};
    let mut sb = AntSpawnSandbox::new("definitely-not-a-real-spawn-binary");
    let w = Workspace {
        root: ".".into(),
        mode: WorkspaceMode::CopyBack,
    };
    assert!(matches!(
        sb.open_session("s", &w),
        Err(SandboxError::Unmet(m)) if m.contains("cannot start")
    ));
}
