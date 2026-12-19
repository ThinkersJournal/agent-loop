kind: test: the live antspawn test reports as ignored, bounds its wait and checks the host root
---
`tests/antspawn_live.rs` is now `#[ignore]`d, so a default run reports it as ignored and not as passed; with `--ignored` and `AGENT_LOOP_LIVE_SPAWN` unset it fails. It runs the session on a worker thread and fails after 90 seconds, and it checks that a staged file has not reached the host root and that nothing else is staged. ROADMAP W13 records the antspawn lane's first run of the earlier version (passed, 10.42 s) and the corrected expectation for the mutation run.
