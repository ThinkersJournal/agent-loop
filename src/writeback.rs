// SPDX-License-Identifier: MIT OR Apache-2.0
//! B2 write-back as a tool call (`docs/SANDBOX.md` 5.6, "B2 write-back" steps 3-7 and "What the model sees").
//!
//! The model asks for the boundary with `workspace_writeback`. The harness diffs the working copy, **asks a person**
//! ([`Approver`]) about the exact change set, applies it only if answered yes, and writes one [`Ledger`] line for the set and one
//! per approved held path. Apply is `Ask` by default and there is no "allow without asking" setting: [`WritePolicy`] has only
//! `Ask` and `Deny`. The tool exists only in `CopyBack`; under `Bind` it is not offered and a direct call is refused and ledgered.
//!
//! The tool name has an underscore, not the design's dot, because common model providers reject dots in tool names.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::changeset::{ApplyError, ChangeSet, Manifest, RealTree, WorkCopy, apply, diff};
use crate::driver::{ToolHost, ToolOutcome};
use crate::records::{Records, RecordsError, ResumeFacts, WorkspaceRecord};
use crate::tooldef::ToolDef;
use crate::workspace::WorkspaceMode;

/// The tool's name as the model sees it.
pub const TOOL_NAME: &str = "workspace_writeback";

/// What the person answered about one change set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Deny,
    /// Apply the set. `approved` names the held paths (protected, delete, build script) the person approved one by one.
    Approve {
        approved: BTreeSet<String>,
    },
}

/// The Ask. Implemented by the consent channel; the loop never answers for a person.
pub trait Approver {
    fn ask(&mut self, set: &ChangeSet, set_hash: &str) -> Decision;
}

/// Policy for the write-back tool. There is deliberately no `Allow`: reaching the real tree always needs a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WritePolicy {
    #[default]
    Ask,
    Deny,
}

/// One audit line.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LedgerLine {
    /// `writeback.set` for the whole set, `writeback.path` for one approved held path, `writeback.refused` for a call that was
    /// not allowed to ask.
    pub event: String,
    pub set_hash: String,
    pub path: Option<String>,
    /// `approved` (the person said yes: written before the real tree is touched), `applied`, `denied`, `empty`, `failed:<why>`,
    /// `policy-deny`, `not-copy-back`, `ledger-failed`.
    pub outcome: String,
    /// The sub-agent whose write-back this line belongs to (its session id), or `None` for the top-level agent. Lines written before this field
    /// existed read back with `None`; a `None` is left out of the written line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// A ledger line that could not be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerError(pub String);

impl std::fmt::Display for LedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ledger: {}", self.0)
    }
}
impl std::error::Error for LedgerError {}

/// Where audit lines go. `record` says whether the line was written. A write-back writes its `approved` line **before** the real
/// tree changes and refuses to apply when that line cannot be written: an audit trail that cannot stop the action it audits is
/// not an audit trail. A line that cannot be written after the apply is reported (`Recorded::ledger_error`), never dropped.
pub trait Ledger {
    fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError>;
}

/// Wraps a [`Ledger`] for one write-back: keeps the first error of the lines whose failure cannot stop anything.
pub(crate) struct Audit<'a, G> {
    pub(crate) ledger: &'a mut G,
    pub(crate) first_error: Option<String>,
}

impl<'a, G: Ledger> Audit<'a, G> {
    pub(crate) fn new(ledger: &'a mut G) -> Self {
        Self {
            ledger,
            first_error: None,
        }
    }
    /// A line whose failure cannot undo anything (a refusal, a denial, a line after the apply): kept, reported later.
    pub(crate) fn put(&mut self, line: LedgerLine) {
        if let Err(e) = self.ledger.record(line) {
            self.first_error.get_or_insert(e.to_string());
        }
    }
    /// The line that must be written before the real tree changes. `Err` means do not apply.
    pub(crate) fn gate(&mut self, line: LedgerLine) -> Result<(), String> {
        match self.ledger.record(line) {
            Ok(()) => Ok(()),
            Err(e) => {
                let msg = e.to_string();
                self.first_error.get_or_insert(msg.clone());
                Err(msg)
            }
        }
    }
}

/// A [`Ledger`] on a file: one JSON line per audit line, appended, and `sync_all` after every line, so a line that `record`
/// answers `Ok` for has been handed to the disk (what the disk does with its own cache is the disk's). A line that cannot be
/// written or synced is an error, and a write-back then refuses to apply.
pub struct FsLedger {
    file: std::fs::File,
}

impl FsLedger {
    /// Open `path` for appending, creating it if absent. The parent directory must exist.
    pub fn open(path: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        Ok(Self { file })
    }
}

impl Ledger for FsLedger {
    fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError> {
        use std::io::Write;
        let mut text = serde_json::to_string(&line).map_err(|e| LedgerError(e.to_string()))?;
        text.push('\n');
        self.file
            .write_all(text.as_bytes())
            .and_then(|()| self.file.sync_all())
            .map_err(|e| LedgerError(e.to_string()))
    }
}

/// In-memory ledger, for tests.
#[derive(Default)]
pub struct MemoryLedger {
    pub lines: Vec<LedgerLine>,
}
impl Ledger for MemoryLedger {
    fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError> {
        self.lines.push(line);
        Ok(())
    }
}

/// How a write-back call ended.
#[derive(Debug, PartialEq, Eq)]
pub enum WriteBack {
    /// Nothing differs from the base.
    Empty,
    /// The policy or mode did not allow asking. The real tree was not touched.
    Refused(&'static str),
    Denied {
        set_hash: String,
    },
    Applied {
        set_hash: String,
        paths: Vec<String>,
    },
    Failed {
        set_hash: String,
        error: ApplyError,
    },
}

/// Run one write-back. Never touches `real` unless `approver` said yes and `apply` passed every check.
#[allow(clippy::too_many_arguments)]
pub fn write_back(
    mode: WorkspaceMode,
    policy: WritePolicy,
    base: &Manifest,
    work_manifest: &Manifest,
    work: &impl WorkCopy,
    real: &mut impl RealTree,
    approver: &mut impl Approver,
    ledger: &mut impl Ledger,
) -> WriteBack {
    run(
        mode,
        policy,
        base,
        work_manifest,
        work,
        real,
        approver,
        ledger,
        None,
    )
    .outcome
}

/// A write-back call and what happened to its record (`docs/RUN-RECORD.md` 3).
#[derive(Debug, PartialEq, Eq)]
pub struct Recorded {
    pub outcome: WriteBack,
    /// A record could not be written. When the intent could not, `outcome` is `Refused` and nothing was written. When the closing
    /// `done` could not, `outcome` is still what really happened (an apply that succeeded is still `Applied`), and a resumed
    /// session will see an unfinished intent.
    pub record_error: Option<String>,
    /// A ledger line could not be written (the first such error). When the `approved` line could not, `outcome` is `Refused` and
    /// nothing was written. When a line after the apply could not, `outcome` is still what really happened.
    pub ledger_error: Option<String>,
}

/// [`write_back`] with the run record kept: a `writeback.intent` is appended **before** `apply` touches the real tree, and a
/// `writeback.done` after every outcome. **Fail closed:** if the intent cannot be recorded, the real tree is not touched.
#[allow(clippy::too_many_arguments)]
pub fn write_back_recorded(
    records: &dyn Records,
    session: &str,
    mode: WorkspaceMode,
    policy: WritePolicy,
    base: &Manifest,
    work_manifest: &Manifest,
    work: &impl WorkCopy,
    real: &mut impl RealTree,
    approver: &mut impl Approver,
    ledger: &mut impl Ledger,
) -> Recorded {
    run(
        mode,
        policy,
        base,
        work_manifest,
        work,
        real,
        approver,
        ledger,
        Some((records, session)),
    )
}

#[allow(clippy::too_many_arguments)]
fn run(
    mode: WorkspaceMode,
    policy: WritePolicy,
    base: &Manifest,
    work_manifest: &Manifest,
    work: &impl WorkCopy,
    real: &mut impl RealTree,
    approver: &mut impl Approver,
    ledger: &mut impl Ledger,
    rec: Option<(&dyn Records, &str)>,
) -> Recorded {
    let mut audit = Audit::new(ledger);
    let mut out = run_inner(
        mode,
        policy,
        base,
        work_manifest,
        work,
        real,
        approver,
        &mut audit,
        rec,
    );
    out.ledger_error = audit.first_error;
    out
}

#[allow(clippy::too_many_arguments)]
fn run_inner(
    mode: WorkspaceMode,
    policy: WritePolicy,
    base: &Manifest,
    work_manifest: &Manifest,
    work: &impl WorkCopy,
    real: &mut impl RealTree,
    approver: &mut impl Approver,
    audit: &mut Audit<'_, impl Ledger>,
    rec: Option<(&dyn Records, &str)>,
) -> Recorded {
    let line = |event: &str, set_hash: &str, path: Option<&str>, outcome: String| LedgerLine {
        event: event.into(),
        set_hash: set_hash.into(),
        path: path.map(str::to_string),
        outcome,
        agent: None,
    };
    // Appends one record; a failure is carried, never swallowed.
    let record = |r: WorkspaceRecord| -> Option<String> {
        let (records, session) = rec?;
        records
            .append_record(session, &r)
            .err()
            .map(|e| e.to_string())
    };
    let done = |set_hash: &str, outcome: String, approved: Vec<String>| WorkspaceRecord::Done {
        set_hash: set_hash.into(),
        outcome,
        approved,
    };
    if mode != WorkspaceMode::CopyBack {
        audit.put(line("writeback.refused", "-", None, "not-copy-back".into()));
        let record_error = record(done("-", "not-copy-back".into(), vec![]));
        return Recorded {
            outcome: WriteBack::Refused("write-back exists only in copy-back mode"),
            record_error,
            ledger_error: None,
        };
    }
    if policy == WritePolicy::Deny {
        audit.put(line("writeback.refused", "-", None, "policy-deny".into()));
        let record_error = record(done("-", "policy-deny".into(), vec![]));
        return Recorded {
            outcome: WriteBack::Refused("policy denies write-back"),
            record_error,
            ledger_error: None,
        };
    }
    let set = diff(base, work_manifest);
    let set_hash = set.hash();
    if set.is_empty() {
        audit.put(line("writeback.set", &set_hash, None, "empty".into()));
        let record_error = record(done(&set_hash, "empty".into(), vec![]));
        return Recorded {
            outcome: WriteBack::Empty,
            record_error,
            ledger_error: None,
        };
    }
    // Fail closed (`docs/SUBAGENTS.md` 3b): a recorded write-back does not send the same set twice in one record session, and it does
    // not go on when its records cannot be trusted. This comes before the person is asked, and it writes no record: a `done` here
    // would settle an unfinished intent that a person still has to check.
    if let Some((records, session)) = rec
        && let Some((why, outcome)) = repeat_refusal(records, session, &set_hash)
    {
        audit.put(line("writeback.refused", &set_hash, None, outcome.into()));
        return Recorded {
            outcome: WriteBack::Refused(why),
            record_error: None,
            ledger_error: None,
        };
    }
    let approved = match approver.ask(&set, &set_hash) {
        Decision::Deny => {
            audit.put(line("writeback.set", &set_hash, None, "denied".into()));
            let record_error = record(done(&set_hash, "denied".into(), vec![]));
            return Recorded {
                outcome: WriteBack::Denied { set_hash },
                record_error,
                ledger_error: None,
            };
        }
        // Approving a path that is not held changes nothing: only held paths consult this set.
        Decision::Approve { approved } => approved,
    };
    // Fail closed: the `approved` line is written before the intent and before the first byte of the real tree changes; if it
    // cannot be written, nothing is applied (and no intent is left unfinished).
    if audit
        .gate(line("writeback.set", &set_hash, None, "approved".into()))
        .is_err()
    {
        let record_error = record(done(&set_hash, "ledger-failed".into(), vec![]));
        return Recorded {
            outcome: WriteBack::Refused("the audit line could not be written; nothing was written"),
            record_error,
            ledger_error: None,
        };
    }
    // Fail closed: the intent is durable before the first byte of the real tree changes.
    if rec.is_some() {
        let intent = WorkspaceRecord::Intent {
            set_hash: set_hash.clone(),
            paths: set.changes.iter().map(|c| c.path.clone()).collect(),
        };
        if let Some(e) = record(intent) {
            audit.put(line(
                "writeback.refused",
                &set_hash,
                None,
                "record-failed".into(),
            ));
            return Recorded {
                outcome: WriteBack::Refused(
                    "the intent could not be recorded; nothing was written",
                ),
                record_error: Some(e),
                ledger_error: None,
            };
        }
    }
    let held_approved: Vec<String> = set
        .needing_approval()
        .iter()
        .filter(|c| approved.contains(&c.path))
        .map(|c| c.path.clone())
        .collect();
    match apply(&set, &set_hash, &approved, work, real) {
        Ok(paths) => {
            for c in set.needing_approval() {
                audit.put(line(
                    "writeback.path",
                    &set_hash,
                    Some(&c.path),
                    "approved".into(),
                ));
            }
            audit.put(line("writeback.set", &set_hash, None, "applied".into()));
            let record_error = record(done(&set_hash, "applied".into(), held_approved));
            Recorded {
                outcome: WriteBack::Applied { set_hash, paths },
                record_error,
                ledger_error: None,
            }
        }
        Err(error) => {
            audit.put(line(
                "writeback.set",
                &set_hash,
                None,
                format!("failed:{error}"),
            ));
            let record_error = record(done(&set_hash, format!("failed:{error}"), vec![]));
            Recorded {
                outcome: WriteBack::Failed { set_hash, error },
                record_error,
                ledger_error: None,
            }
        }
    }
}

/// Why a recorded write-back of `set_hash` must not go on, from the session's records: the message for the model and the word for
/// the audit line. `None` when the records are readable, intact, and hold neither an applied nor an unfinished write-back of this set.
pub(crate) fn repeat_refusal(
    records: &dyn Records,
    session: &str,
    set_hash: &str,
) -> Option<(&'static str, &'static str)> {
    let listing = match records.list(session) {
        Ok(listing) => listing,
        Err(_) => {
            return Some((
                "the records could not be read; nothing was written",
                "records-unreadable",
            ));
        }
    };
    let facts = crate::records::ResumeFacts::fold(&listing);
    if !facts.is_intact() {
        return Some((
            "the records are damaged; a person must check them before anything is written",
            "records-damaged",
        ));
    }
    let applied = facts.done.iter().any(|d| {
        matches!(d, WorkspaceRecord::Done { set_hash: h, outcome, .. }
            if h == set_hash && outcome.starts_with("applied"))
    });
    if applied {
        return Some(("this set was already applied", "repeat-applied"));
    }
    let unfinished = crate::records::ResumeFacts::unfinished_hashes(&listing)
        .iter()
        .any(|h| h == set_hash);
    if unfinished {
        return Some((
            "an earlier write-back of this set did not finish; a person must check the real tree",
            "repeat-unfinished",
        ));
    }
    None
}

/// What a resumed session found when it checked an unfinished write-back against the real tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Recovery {
    /// There was no unfinished intent.
    NothingPending,
    /// Every path in the set already holds its new content: recorded as `applied-recovered`.
    Applied,
    /// Every path still holds its base content: recorded as `failed:interrupted`. Safe to propose again.
    NotApplied,
    /// Some paths were written and some were not (or differ from both). **Nothing is recorded and nothing is retried**: the
    /// person is told.
    Partial {
        written: Vec<String>,
        untouched: Vec<String>,
        other: Vec<String>,
    },
    /// The working copy no longer produces the change set the intent named, so the paths cannot be judged. Nothing is recorded.
    Unjudgeable,
}

/// Settle an unfinished `writeback.intent` (`docs/RUN-RECORD.md` 3, point 3) by recomputing, per path, whether the real tree
/// holds the change set's new content, its base content, or neither. Needs the base manifest and the working copy's manifest the
/// intent was made from. Records the verdict only when it is certain (`Applied`, `NotApplied`).
pub fn recover_unfinished(
    records: &dyn Records,
    session: &str,
    facts: &ResumeFacts,
    base: &Manifest,
    work_manifest: &Manifest,
    real: &impl RealTree,
) -> Result<Recovery, RecordsError> {
    let Some(WorkspaceRecord::Intent { set_hash, .. }) = &facts.unfinished else {
        return Ok(Recovery::NothingPending);
    };
    let set = diff(base, work_manifest);
    if set.hash() != *set_hash {
        return Ok(Recovery::Unjudgeable);
    }
    let (mut written, mut untouched, mut other) = (vec![], vec![], vec![]);
    for c in &set.changes {
        let actual = real.hash_of(&c.path);
        // A path whose base and new content are equal cannot be told apart; it counts as written (nothing to redo).
        if actual == c.new {
            written.push(c.path.clone());
        } else if actual == c.base {
            untouched.push(c.path.clone());
        } else {
            other.push(c.path.clone());
        }
    }
    let verdict = if untouched.is_empty() && other.is_empty() {
        Recovery::Applied
    } else if written.is_empty() && other.is_empty() {
        Recovery::NotApplied
    } else {
        return Ok(Recovery::Partial {
            written,
            untouched,
            other,
        });
    };
    let outcome = match verdict {
        Recovery::Applied => "applied-recovered",
        _ => "failed:interrupted",
    };
    records.append_record(
        session,
        &WorkspaceRecord::Done {
            set_hash: set_hash.clone(),
            outcome: outcome.into(),
            approved: vec![],
        },
    )?;
    Ok(verdict)
}

/// What a resumed session learned about its workspace, ready to show a person or put in the model's context.
#[derive(Debug, PartialEq, Eq)]
pub struct ResumeReport {
    /// The facts **after** any recovery that was recorded.
    pub facts: ResumeFacts,
    pub recovery: Recovery,
    /// Plain-language lines, one per thing the person should know. Empty means nothing is wrong that the record can show; it does
    /// not rule out a record lost whole at the end (`docs/RUN-RECORD.md` 4).
    pub notes: Vec<String>,
}

/// The host-side resume step (`docs/RUN-RECORD.md` 6, item 3): read the records, settle an unfinished write-back against the real
/// tree with [`recover_unfinished`], and say in words what was found. Damage is reported, never trusted; a partly applied
/// write-back is reported and not retried.
pub fn check_resume(
    records: &dyn Records,
    session: &str,
    base: &Manifest,
    work_manifest: &Manifest,
    real: &impl RealTree,
) -> Result<ResumeReport, RecordsError> {
    let before = records.resume_facts(session)?;
    let recovery = recover_unfinished(records, session, &before, base, work_manifest, real)?;
    let facts = match recovery {
        // A verdict was recorded: read again so `unfinished` is the truth now.
        Recovery::Applied | Recovery::NotApplied => records.resume_facts(session)?,
        _ => before,
    };
    let mut notes = Vec::new();
    if !facts.torn.is_empty() {
        notes.push(format!(
            "record(s) {:?} are damaged and were not trusted",
            facts.torn
        ));
    }
    for g in &facts.gaps {
        notes.push(format!("record(s) {}..={} are missing", g.start(), g.end()));
    }
    if !facts.unknown.is_empty() {
        notes.push(format!(
            "record(s) {:?} are in a format this version cannot read",
            facts.unknown
        ));
    }
    match &recovery {
        Recovery::NothingPending => {}
        Recovery::Applied => notes.push(
            "an interrupted write-back was found already applied to the real tree".into(),
        ),
        Recovery::NotApplied => notes.push(
            "an interrupted write-back had not been applied; it is safe to propose again".into(),
        ),
        Recovery::Partial {
            written,
            untouched,
            other,
        } => notes.push(format!(
            "an interrupted write-back is PARTLY applied (written {written:?}, untouched {untouched:?}, changed otherwise {other:?}); it was not retried, a person must decide"
        )),
        Recovery::Unjudgeable => notes.push(
            "an unfinished write-back could not be checked, because the working copy no longer matches it; it was not retried".into(),
        ),
    }
    Ok(ResumeReport {
        facts,
        recovery,
        notes,
    })
}

/// The one tool's definition, or none when it must not be offered.
pub(crate) fn tool_definitions(mode: WorkspaceMode, policy: WritePolicy) -> Vec<ToolDef> {
    if mode != WorkspaceMode::CopyBack || policy == WritePolicy::Deny {
        return vec![];
    }
    vec![ToolDef::new(
        TOOL_NAME,
        "Ask a person to write your staged edits to the real project. Until then edits are only proposed.",
        serde_json::json!({"type":"object","properties":{}}),
    )]
}

/// What the model is told about a write-back, and the new base after one: `(is_error, text)`.
fn tool_outcome(base: &mut Manifest, work: &impl WorkCopy, out: &WriteBack) -> (bool, String) {
    match out {
        WriteBack::Empty => (false, "nothing to write back".into()),
        WriteBack::Refused(why) => (true, (*why).into()),
        WriteBack::Denied { .. } => (true, "the person declined the write-back".into()),
        WriteBack::Applied { paths, .. } => {
            // The real tree now matches the work copy for these paths: the next write-back diffs from here.
            for p in paths {
                match work.read(p) {
                    Some(b) => {
                        base.0
                            .insert(p.clone(), crate::changeset::FileStamp::of(&b));
                    }
                    None => {
                        base.0.remove(p);
                    }
                }
            }
            (false, format!("written: {}", paths.join(", ")))
        }
        WriteBack::Failed { error, .. } => (true, error.to_string()),
    }
}

/// The tool as a [`ToolHost`]: offered only in `CopyBack` and not when the policy denies.
pub struct WriteBackTool<W, R, A, L> {
    pub mode: WorkspaceMode,
    pub policy: WritePolicy,
    pub base: Manifest,
    pub work: W,
    pub real: R,
    pub approver: A,
    pub ledger: L,
    /// Reads the working copy's current manifest.
    pub manifest_of: fn(&W) -> Manifest,
}

impl<W: WorkCopy, R: RealTree, A: Approver, L: Ledger> ToolHost for WriteBackTool<W, R, A, L> {
    fn definitions(&self) -> Vec<ToolDef> {
        tool_definitions(self.mode, self.policy)
    }

    async fn call(&mut self, _id: &str, name: &str, _args: &serde_json::Value) -> ToolOutcome {
        if name != TOOL_NAME {
            return ToolOutcome::error(format!("unknown tool {name}"));
        }
        let manifest = (self.manifest_of)(&self.work);
        let rec = run(
            self.mode,
            self.policy,
            &self.base,
            &manifest,
            &self.work,
            &mut self.real,
            &mut self.approver,
            &mut self.ledger,
            None,
        );
        let (is_error, mut text) = tool_outcome(&mut self.base, &self.work, &rec.outcome);
        if let Some(e) = &rec.ledger_error {
            text.push_str(&format!(
                "\nWARNING: an audit line could not be written ({e}); tell the person"
            ));
        }
        if is_error {
            ToolOutcome::error(text)
        } else {
            ToolOutcome::ok(text)
        }
    }
}

/// [`WriteBackTool`] that keeps the run record (`docs/RUN-RECORD.md`): it calls [`write_back_recorded`], so the intent is durable
/// before the real tree changes and every outcome is recorded. A separate type, so `WriteBackTool`'s public fields stay as they
/// were. If the intent cannot be recorded the write does not happen and the model is told why; if only the closing record fails,
/// the result is what really happened plus a warning the person should hear, and a resumed session will see an unfinished intent.
pub struct RecordedWriteBackTool<W, R, A, L> {
    pub mode: WorkspaceMode,
    pub policy: WritePolicy,
    pub base: Manifest,
    pub work: W,
    pub real: R,
    pub approver: A,
    pub ledger: L,
    /// Reads the working copy's current manifest.
    pub manifest_of: fn(&W) -> Manifest,
    pub records: Arc<dyn Records>,
    /// The session the records belong to.
    pub session: String,
}

impl<W: WorkCopy, R: RealTree, A: Approver, L: Ledger> ToolHost
    for RecordedWriteBackTool<W, R, A, L>
{
    fn definitions(&self) -> Vec<ToolDef> {
        tool_definitions(self.mode, self.policy)
    }

    async fn call(&mut self, _id: &str, name: &str, _args: &serde_json::Value) -> ToolOutcome {
        if name != TOOL_NAME {
            return ToolOutcome::error(format!("unknown tool {name}"));
        }
        let manifest = (self.manifest_of)(&self.work);
        let rec = write_back_recorded(
            &*self.records,
            &self.session,
            self.mode,
            self.policy,
            &self.base,
            &manifest,
            &self.work,
            &mut self.real,
            &mut self.approver,
            &mut self.ledger,
        );
        let (is_error, mut text) = tool_outcome(&mut self.base, &self.work, &rec.outcome);
        if let Some(e) = &rec.record_error {
            text.push_str(&format!(
                "\nWARNING: the run record could not be written ({e}); tell the person"
            ));
        }
        if let Some(e) = &rec.ledger_error {
            text.push_str(&format!(
                "\nWARNING: an audit line could not be written ({e}); tell the person"
            ));
        }
        if is_error {
            ToolOutcome::error(text)
        } else {
            ToolOutcome::ok(text)
        }
    }
}
