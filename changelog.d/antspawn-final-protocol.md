kind: **BREAKING**: `AntSpawnSession` matches AntSpawn's final session protocol; `persistant` raised
---
- `AntSpawnSession::changes` recomputes AntSpawn's `set_hash` (new `staged_set_hash`) and refuses a file list that does not match it.
- `close` is sent without an `id` and accepts `{"op":"closed"}`. Before, AntSpawn would have refused the line.
- `ChildLines::start` reads the `opened` line `spawn session --root` writes first (new `expect_opened`), so a refusal to open is now an error from `open_session`.
- A reply missing one of its lists is a protocol error, no longer read as empty: an `applied` without `conflicts` no longer counts as written.
- An `error` reply without an `id` is reported as a refusal with its message.
- Dependencies: `persistant` raised from 0.19.0 to 0.28.5 (no code change needed here); `serde_json` 1.0.157 (RUSTSEC-2026-0649/0650); `serde` 1.0.230 (1.0.229 yanked).

Tested against the scripted fake and AntSpawn's pinned `set_hash` vectors (`tests/antspawn.rs`); not run against a real `spawn`.
