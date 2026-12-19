kind: test: opt-in live test of the antspawn path (W13)
---
Adds `tests/antspawn_live.rs`: a test of `ChildLines` and `AntSpawnSandbox::open_session` against a real `spawn session`, opt-in by `AGENT_LOOP_LIVE_SPAWN` (unset, it prints a skip line and returns) and never part of default CI. Only the skip path has been run; ROADMAP W13 says so and gives the command. macOS CI: the per-process counter in the real-`fs` test directory names (0.9.3) has held over four CI runs (#67, #68 and main at a5b7b83 and d732f71); the cause of the earlier failure remains probable, not proven.
