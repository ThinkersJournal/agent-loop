// SPDX-License-Identifier: MIT OR Apache-2.0
//! `ChildLines` against a stand-in `spawn` (a shell script), on Unix: dropping it ends the child's input AND waits for the
//! child to exit. The script answers `opened`, reads until its input ends, pauses one second, then writes a marker file.
//! After the drop returns the marker must exist; a drop that returned without waiting would leave it absent.
#![cfg(unix)]
use agent_loop::{ChildLines, Lines, Workspace, WorkspaceMode};
use std::os::unix::fs::PermissionsExt;

#[test]
fn dropping_child_lines_waits_for_the_child_to_exit() {
    let dir = std::env::temp_dir().join(format!("agent-loop-child-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join("child-exited");
    let _ = std::fs::remove_file(&marker);
    let script = dir.join("fake-spawn.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho '{{\"op\":\"opened\",\"workspace\":\"copy-back\"}}'\ncat >/dev/null\nsleep 1\ntouch '{}'\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let ws = Workspace {
        root: dir.display().to_string(),
        mode: WorkspaceMode::CopyBack,
    };
    let mut lines = ChildLines::start(&script, &ws).expect("the stand-in answers opened");
    // The pipe works both ways before the drop: a line sent is accepted.
    lines.send("{\"op\":\"noop\"}").unwrap();
    assert!(
        !marker.exists(),
        "the child has not exited while the session is open"
    );
    drop(lines);
    assert!(
        marker.exists(),
        "drop returned before the child exited (it must close the input and wait)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
