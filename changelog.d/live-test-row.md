kind: test: opt-in live test of the antspawn path (W13)
---
Adds `tests/antspawn_live.rs`: a test of `ChildLines` and `AntSpawnSandbox::open_session` against a real `spawn session`, opt-in by `AGENT_LOOP_LIVE_SPAWN` (unset, it prints a skip line and returns) and never part of default CI. Only the skip path has been run; ROADMAP W13 says so and gives the command.
