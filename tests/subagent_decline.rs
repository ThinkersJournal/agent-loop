// SPDX-License-Identifier: MIT OR Apache-2.0
//! A sub-agent whose write-back a person declines: the parent's outcome is an error, not the child's cheerful answer. Against mock models.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use agent_loop::{
    Approver, Capabilities, ChangeSet, CountingLedger, Decision, DeclineCounter, Ledger,
    LedgerError, LedgerLine, Manifest, MemoryStore, Model, ModelError, ModelRequest, ModelStream,
    RealTree, Recipe, SpendPool, SubAgentTool, TOOL_NAME, ToolHost, WorkCopy, WorkspaceMode,
    WriteBackTool, WritePolicy, hash_bytes,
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

fn ten() -> E {
    let mut u = Usage::default();
    u.input_tokens = Some(6);
    u.output_tokens = Some(4);
    E::final_response(u)
}

/// A child that asks to write back, then answers.
fn asks_then(text: &str) -> Mock {
    Mock(MockCompletionModel::from_stream_turns([
        vec![E::tool_call("w1", TOOL_NAME, serde_json::json!({})), ten()],
        vec![E::text(text), ten()],
    ]))
}

/// A tree the test keeps a handle on after the child's tools are dropped.
#[derive(Clone, Default)]
struct Tree(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);
impl Tree {
    fn of(files: &[(&str, &str)]) -> Self {
        Self(Arc::new(Mutex::new(
            files
                .iter()
                .map(|(p, b)| (p.to_string(), b.as_bytes().to_vec()))
                .collect(),
        )))
    }
    fn manifest(&self) -> Manifest {
        let g = self.0.lock().unwrap();
        Manifest::from_files(g.iter().map(|(p, b)| (p.as_str(), b.as_slice())))
    }
}
impl RealTree for Tree {
    fn hash_of(&self, p: &str) -> Option<String> {
        self.0.lock().unwrap().get(p).map(|b| hash_bytes(b))
    }
    fn write(&mut self, p: &str, b: &[u8]) -> Result<(), String> {
        self.0.lock().unwrap().insert(p.into(), b.to_vec());
        Ok(())
    }
    fn remove(&mut self, p: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(p);
        Ok(())
    }
}
impl WorkCopy for Tree {
    fn read(&self, p: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(p).cloned()
    }
}

/// Answers the same way every time and counts how often it was asked.
struct Who {
    answer: Decision,
    asked: Arc<AtomicUsize>,
}
impl Approver for Who {
    fn ask(&mut self, _: &ChangeSet, _: &str) -> Decision {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.answer.clone()
    }
}

/// A ledger the test can read after the child ends.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<LedgerLine>>>);
impl Ledger for Lines {
    fn record(&mut self, line: LedgerLine) -> Result<(), LedgerError> {
        self.0.lock().unwrap().push(line);
        Ok(())
    }
}

type ChildTools = WriteBackTool<Tree, Tree, Who, CountingLedger<Lines>>;

struct World {
    real: Tree,
    asked: Arc<AtomicUsize>,
    lines: Lines,
    counter: DeclineCounter,
}
impl World {
    fn new() -> Self {
        Self {
            real: Tree::of(&[("a.rs", "1")]),
            asked: Arc::new(AtomicUsize::new(0)),
            lines: Lines::default(),
            counter: DeclineCounter::new(),
        }
    }
    /// A child recipe over `work` (the child's copy) that writes back into `self.real`.
    fn recipe(
        &self,
        answer: Decision,
        policy: WritePolicy,
        counted: bool,
    ) -> Recipe<Mock, ChildTools, MemoryStore> {
        let work = Tree::of(&[("a.rs", "2")]);
        let tools = WriteBackTool {
            mode: WorkspaceMode::CopyBack,
            policy,
            base: self.real.manifest(),
            work,
            real: self.real.clone(),
            approver: Who {
                answer,
                asked: self.asked.clone(),
            },
            ledger: CountingLedger::new(self.lines.clone(), self.counter.clone()),
            manifest_of: |w: &Tree| w.manifest(),
        };
        let mut r = Recipe::new(
            asks_then("I tried to save it"),
            tools,
            MemoryStore::new(),
            8,
        );
        if counted {
            r.declines = Some(self.counter.clone());
        }
        r
    }
}

fn yes() -> Decision {
    Decision::Approve {
        approved: BTreeSet::new(),
    }
}

async fn call(t: &mut impl ToolHost, id: &str) -> agent_loop::ToolOutcome {
    t.call(
        id,
        "agent_run",
        &serde_json::json!({"task": "t", "role": "r"}),
    )
    .await
}

#[tokio::test]
async fn a_declined_write_back_is_an_error_for_the_parent_that_still_carries_the_childs_answer() {
    let w = World::new();
    let r = std::cell::RefCell::new(Some(w.recipe(Decision::Deny, WritePolicy::Ask, true)));
    let mut t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        r.borrow_mut().take()
    });
    let out = call(&mut t, "c1").await;
    assert!(out.is_error, "{}", out.text);
    assert!(out.text.contains("declined"), "{}", out.text);
    assert!(
        out.text.contains("real project is untouched"),
        "{}",
        out.text
    );
    assert!(out.text.contains("I tried to save it"), "{}", out.text);
    assert_eq!(
        w.asked.load(Ordering::SeqCst),
        1,
        "the person was asked once"
    );
    assert_eq!(
        w.real.manifest(),
        Tree::of(&[("a.rs", "1")]).manifest(),
        "the real tree is untouched"
    );
    // The counting ledger passed every line on to the host's ledger.
    assert!(
        w.lines
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.outcome == "denied")
    );
}

#[tokio::test]
async fn an_approved_write_back_is_an_ordinary_answer_and_the_tree_changes() {
    // The control for the test above.
    let w = World::new();
    let r = std::cell::RefCell::new(Some(w.recipe(yes(), WritePolicy::Ask, true)));
    let mut t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        r.borrow_mut().take()
    });
    let out = call(&mut t, "c1").await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.text, "I tried to save it");
    assert_eq!(w.real.manifest(), Tree::of(&[("a.rs", "2")]).manifest());
    assert_eq!(w.counter.count(), 0);
}

#[test]
fn the_counting_ledger_counts_a_person_saying_no_and_a_policy_refusing_and_forwards_every_line() {
    // A write-back the policy refuses is never offered to a model through a driver (the tool is hidden), so this reaches the ledger by hand.
    let (lines, counter) = (Lines::default(), DeclineCounter::new());
    let mut ledger = CountingLedger::new(lines.clone(), counter.clone());
    let line = |outcome: &str| LedgerLine {
        event: "writeback.set".into(),
        set_hash: "h".into(),
        path: None,
        outcome: outcome.into(),
        agent: None,
    };
    for outcome in [
        "approved",
        "applied",
        "empty",
        "failed:x",
        "ledger-failed",
        "record-failed",
    ] {
        ledger.record(line(outcome)).unwrap();
    }
    assert_eq!(counter.count(), 0, "none of these is a decline");
    for (n, outcome) in ["denied", "policy-deny", "not-copy-back"]
        .into_iter()
        .enumerate()
    {
        ledger.record(line(outcome)).unwrap();
        assert_eq!(counter.count(), n + 1, "{outcome}");
    }
    assert_eq!(
        lines.0.lock().unwrap().len(),
        9,
        "every line reached the host's ledger"
    );
}

#[tokio::test]
async fn only_this_childs_declines_count_not_an_earlier_childs() {
    // One counter shared by two children: the first is declined, the second approved. The second's outcome is ordinary.
    let w = World::new();
    let recipes = std::cell::RefCell::new(vec![
        w.recipe(yes(), WritePolicy::Ask, true),
        w.recipe(Decision::Deny, WritePolicy::Ask, true),
    ]);
    let mut t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        recipes.borrow_mut().pop()
    });
    assert!(call(&mut t, "c1").await.is_error, "the declined child");
    let second = call(&mut t, "c2").await;
    assert!(!second.is_error, "{}", second.text);
}

#[tokio::test]
async fn a_recipe_with_no_counter_reports_the_childs_answer_as_it_is() {
    // The documented limit: the tool can only count what the host wired through `Recipe::declines`.
    let w = World::new();
    let r = std::cell::RefCell::new(Some(w.recipe(Decision::Deny, WritePolicy::Ask, false)));
    let mut t = SubAgentTool::new("p", SpendPool::new(), move |_: &str, _: &str| {
        r.borrow_mut().take()
    });
    let out = call(&mut t, "c1").await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(
        w.counter.count(),
        1,
        "the ledger did count it; nobody read the counter"
    );
}
