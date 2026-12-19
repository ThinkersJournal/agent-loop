// SPDX-License-Identifier: MIT OR Apache-2.0
//! Live test of the antspawn path against a real `spawn session` child process (ROADMAP W13).
//!
//! `#[ignore]`d as a stated last resort (CIRESNAVE-EXPECTATIONS 5.1g): it needs the real antspawn account on the box that runs
//! it, and no runner has that account (a self-hosted job is undecided: antspawn rows 10, 11 and 30). Owner: the agent-loop lane
//! writes it, the antspawn lane runs it. Detector: the CI job `ignored tests are the declared set` (`tools/check-ignored.py`) lists the ignored
//! tests and fails unless they are exactly this one (accepted as the 5.1g detector by the PM, 2026-12-19, on three conditions:
//! reason string and owner here; a dated by-hand run on a stated cadence, below; counted in the lane's report). Cadence: the
//! antspawn lane runs it on request for each agent-loop release that changes `src/antspawn.rs`, and at least monthly; the dated
//! result goes in ROADMAP W13. it does not run it (that needs the account). A self-hosted job that runs
//! `--ignored` would replace it. This is the repo's only `#[ignore]`. It is `#[ignore]`d on purpose: it needs a real `spawn` and no self-hosted runner exists yet, so the harness reports it as
//! **ignored**, never as passed. Run it with `AGENT_LOOP_LIVE_SPAWN` set to the path of the `spawn` executable, on a box with
//! the antspawn runner installed (the antspawn lane runs it on request). Run with `--ignored` and the variable unset, it
//! **fails** with a message saying so.
//!
//! It covers what the fakes in `tests/antspawn.rs` cannot: `ChildLines` (the pipe: `send`, `recv`, `drop`) and the success
//! path of `AntSpawnSandbox::open_session`. The session runs on a worker thread and the test waits at most 90 seconds for
//! it, so a wedged `spawn`, or a pipe that sent nothing, fails the test instead of hanging it.
//!
//! Run: `AGENT_LOOP_LIVE_SPAWN=<path to spawn.exe> cargo test --test antspawn_live -- --ignored --nocapture`
//! Expected output shape: the lines `LIVE: opened copy-back session`, `LIVE: exec exited 0, stdout contains the echo`,
//! `LIVE: changes staged made.txt, host root untouched`, `LIVE: closed`, and `test result: ok. 1 passed`.

use agent_loop::{AntSpawnSandbox, Sandbox, SandboxError, Workspace, WorkspaceMode};

fn cmd(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

const WAIT: std::time::Duration = std::time::Duration::from_secs(90);

#[test]
#[ignore = "needs a real spawn: set AGENT_LOOP_LIVE_SPAWN and run with -- --ignored --nocapture"]
fn a_real_spawn_session_opens_runs_a_command_stages_a_change_and_closes() {
    let spawn = std::env::var_os("AGENT_LOOP_LIVE_SPAWN").expect(
        "AGENT_LOOP_LIVE_SPAWN is unset: this test needs the path of a real spawn executable",
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        live(spawn);
        let _ = tx.send(());
    });
    match rx.recv_timeout(WAIT) {
        Ok(()) => worker.join().unwrap(),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("no result within {WAIT:?}: a wedged spawn, or a request that was never sent")
        }
        // The worker ended without sending: it panicked; show why.
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            std::panic::resume_unwind(worker.join().unwrap_err())
        }
    }
}

fn live(spawn: std::ffi::OsString) {
    let root = std::env::temp_dir().join(format!("agent-loop-live-spawn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("seed.txt"), "seed").unwrap();
    let ws = Workspace {
        root: root.to_string_lossy().into_owned(),
        mode: WorkspaceMode::CopyBack,
    };

    let mut sb = AntSpawnSandbox::new(spawn);
    sb.open_session("live", &ws).expect("open_session");
    println!("LIVE: opened copy-back session");
    // One session at a time per sandbox value.
    assert!(matches!(
        sb.open_session("live2", &ws),
        Err(SandboxError::Unmet(m)) if m.contains("already open")
    ));
    let s = sb.session.as_mut().expect("a session is open");

    let (echo, write) = if cfg!(windows) {
        (
            cmd(&["cmd", "/c", "echo", "live-hello"]),
            cmd(&["cmd", "/c", "echo made> made.txt"]),
        )
    } else {
        (
            cmd(&["echo", "live-hello"]),
            cmd(&["sh", "-c", "echo made > made.txt"]),
        )
    };
    let r = s.exec(&echo).expect("exec");
    assert_eq!(r.status, "exited");
    assert_eq!(r.exit_code, Some(0));
    assert!(
        String::from_utf8_lossy(&r.stdout).contains("live-hello"),
        "stdout was {:?}",
        r.stdout
    );
    println!("LIVE: exec exited 0, stdout contains the echo");

    let r = s.exec_in(&write, None).expect("exec_in");
    assert_eq!(r.exit_code, Some(0));
    let staged = s.changes().expect("changes");
    assert!(
        staged.added.iter().any(|f| f.path == "made.txt"),
        "staged: {staged:?}"
    );
    assert!(
        staged.modified.is_empty() && staged.deleted.is_empty(),
        "staged: {staged:?}"
    );
    // Copy-back: nothing reaches the host root before an apply.
    assert!(
        !root.join("made.txt").exists(),
        "made.txt reached the host root"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("seed.txt")).unwrap(),
        "seed"
    );
    println!("LIVE: changes staged made.txt, host root untouched");

    s.close().expect("close");
    println!("LIVE: closed");
    assert!(
        !root.join("made.txt").exists(),
        "made.txt reached the host root"
    );
    drop(sb);
    let _ = std::fs::remove_dir_all(&root);
}
