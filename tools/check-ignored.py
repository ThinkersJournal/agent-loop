#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Detector for the repo's #[ignore]d tests (CIRESNAVE-EXPECTATIONS 5.1g).

Reads the output of `cargo test --all-features -- --list --ignored` on stdin and fails unless the ignored tests are exactly
the declared set below, so a second #[ignore] cannot appear unseen and the declared one cannot be renamed unseen.
It does not run the ignored test (that needs a real antspawn account); it only counts and names them.
"""
import re
import sys

DECLARED = {"a_real_spawn_session_opens_runs_a_command_stages_a_change_and_closes"}

found = set()
for line in sys.stdin.read().splitlines():
    m = re.match(r"^(\S.*): test$", line.strip())
    if m:
        found.add(m.group(1))

if found != DECLARED:
    print("ignored tests differ from the declared set (tools/check-ignored.py)")
    print("  declared:", sorted(DECLARED))
    print("  found:   ", sorted(found))
    sys.exit(1)
print(f"ok: {len(found)} ignored test, as declared: {sorted(found)[0]}")
