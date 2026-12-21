// SPDX-License-Identifier: MIT OR Apache-2.0
//! A human-driven write-back: run a command in an AntSpawn copy-back session, look at what it staged, and let a person
//! decide whether it reaches the real project.
//!
//! `cargo run --example writeback -- <path-to-spawn-executable> <project-dir> <program> [args...]`
//!
//! `spawn` is the executable built from the antspawn project, <https://github.com/ThinkersJournal/antspawn> (the `antspawn`
//! name on crates.io is a placeholder, 0.0.0, read 2026-12-20): `cargo build --release --bin spawn` there. The command runs in
//! a copy of `<project-dir>`; nothing reaches the real directory until you type `y`. The same call serves a model-driven run:
//! `StagedWriteBackTool` (a `ToolHost`) wraps this `write_back_staged` call with the session, a policy, an approver and a
//! ledger, and offers it to the model as the `workspace_writeback` tool; the approver is still the person.
//!
//! The pieces: a `Workspace` (root and mode), `AntSpawnSandbox` (opens the session), `WritePolicy::Ask` (there is no policy
//! that applies without asking), an `Approver` (yours: here a terminal prompt) and a `Ledger` (here `MemoryLedger`, which
//! keeps the audit lines in memory; no durable `Ledger` ships, so implement `Ledger::record` to write them somewhere durable).

use std::collections::BTreeSet;
use std::io::{BufRead, Write};

use agent_loop::{
    AntSpawnSandbox, Approver, ChangeSet, Decision, MemoryLedger, Sandbox, Workspace,
    WorkspaceMode, WriteBack, WritePolicy, write_back_staged,
};

/// Asks on the terminal. Held paths are the ones that need a person's word by name: deletes, protected paths such as `.git`,
/// and build scripts. To keep the example short, `y` approves every held path in the set; a real UI shows each one and
/// approves only those the person names.
struct Terminal;

impl Approver for Terminal {
    fn ask(&mut self, set: &ChangeSet, set_hash: &str) -> Decision {
        println!("staged set {set_hash}:\n{set:#?}");
        print!("apply to the real project? [y/N] ");
        std::io::stdout().flush().ok();
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer).ok();
        if answer.trim().eq_ignore_ascii_case("y") {
            let approved: BTreeSet<String> = set
                .needing_approval()
                .iter()
                .map(|c| c.path.clone())
                .collect();
            Decision::Approve { approved }
        } else {
            Decision::Deny
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(spawn), Some(root), Some(program)) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: writeback <spawn-executable> <project-dir> <program> [args...]");
        std::process::exit(2);
    };
    let mut command = vec![program];
    command.extend(args);

    let workspace = Workspace {
        root,
        mode: WorkspaceMode::CopyBack,
    };
    let mut sandbox = AntSpawnSandbox::new(spawn);
    sandbox
        .open_session("writeback-example", &workspace)
        .expect("open the session");
    let session = sandbox.session.as_mut().expect("a session is open");

    let ran = session.exec(&command).expect("exec");
    println!(
        "exit {:?}, stdout: {}",
        ran.exit_code,
        String::from_utf8_lossy(&ran.stdout)
    );

    let mut ledger = MemoryLedger::default();
    match write_back_staged(session, WritePolicy::Ask, &mut Terminal, &mut ledger) {
        WriteBack::Applied { paths, .. } => println!("applied: {paths:?}"),
        WriteBack::Empty => println!("the command changed nothing"),
        WriteBack::Denied { .. } => println!("not applied; the real project is untouched"),
        other => println!("not applied: {other:?}"),
    }
    for line in &ledger.lines {
        println!("ledger: {line:?}");
    }
    session.close().expect("close");
}
