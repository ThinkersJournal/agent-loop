#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Detector for #[ignore]d tests and for the one test the GitHub job skips (CIRESNAVE-EXPECTATIONS 5.1g/5.1h).

Reads the output of `cargo test --all-features -- --list --ignored` on stdin and fails if any test is ignored. It also fails
unless the live test is still defined in tests/antspawn_live.rs, the GitHub test job in ci.yml skips exactly that test by name,
and live-spawn.yml runs it without `--ignored`. It does not run the live test (that needs the self-hosted runner's account).
"""
import re
import sys

LIVE = "a_real_spawn_session_opens_runs_a_command_stages_a_change_and_closes"

found = set()
for line in sys.stdin.read().splitlines():
    m = re.match(r"^(\S.*): test$", line.strip())
    if m:
        found.add(m.group(1))

problems = []
if found:
    problems.append(f"ignored tests found (none are allowed): {sorted(found)}")


def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


if f"fn {LIVE}(" not in read("tests/antspawn_live.rs"):
    problems.append(f"tests/antspawn_live.rs no longer defines {LIVE}")
skips = re.findall(r"--skip (\S+)", read(".github/workflows/ci.yml"))
if skips != [LIVE]:
    problems.append(f".github/workflows/ci.yml skips {skips}, expected exactly [{LIVE}]")
live = read(".github/workflows/live-spawn.yml")
if "--test antspawn_live" not in live or "--ignored" in re.sub(r"(?m)^\s*#.*$", "", live):
    problems.append(".github/workflows/live-spawn.yml must run --test antspawn_live and not use --ignored")

if problems:
    print("tools/check-ignored.py:")
    for p in problems:
        print("  " + p)
    sys.exit(1)
print(f"ok: 0 ignored tests; the GitHub job skips only {LIVE}; live-spawn runs it")
