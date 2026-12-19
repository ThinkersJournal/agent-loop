// SPDX-License-Identifier: MIT OR Apache-2.0
//! Live test of the antspawn path against a real `spawn session` child process (ROADMAP W13).
//!
//! Opt-in: set `AGENT_LOOP_LIVE_SPAWN` to the path of the `spawn` executable. When it is unset the test prints
//! `SKIPPED: AGENT_LOOP_LIVE_SPAWN unset` and returns; **a skip is not a pass**. It is never part of default CI and is run
//! by the antspawn lane on request, on a box with the antspawn runner installed.
//!
//! It covers what the fakes in `tests/antspawn.rs` cannot: `ChildLines` (the pipe: `send`, `recv`, `drop`) and the success
//! path of `AntSpawnSandbox::open_session`.
//!
//! Run: `AGENT_LOOP_LIVE_SPAWN=<path to spawn.exe> cargo test --test antspawn_live -- --nocapture`
//! Expected output shape: the line `LIVE: opened copy-back session`, then `LIVE: exec exited 0, stdout contains the echo`,
//! `LIVE: changes staged made.txt`, `LIVE: closed`, and `test result: ok. 1 passed`.

use agent_loop::{AntSpawnSandbox, Sandbox, SandboxError, Workspace, WorkspaceMode};

fn cmd(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn a_real_spawn_session_opens_runs_a_command_stages_a_change_and_closes() {
    let Some(spawn) = std::env::var_os("AGENT_LOOP_LIVE_SPAWN") else {
        println!("SKIPPED: AGENT_LOOP_LIVE_SPAWN unset");
        return;
    };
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
    println!("LIVE: changes staged made.txt");

    s.close().expect("close");
    println!("LIVE: closed");
    drop(sb);
    let _ = std::fs::remove_dir_all(&root);
}
