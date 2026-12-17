kind: fix: the `opened` line may name a copy-back workspace `copy` or `copy-back`
---
`expect_opened` accepted only `copy-back`; AntSpawn's parser takes both spellings, so the client now does too (`bind` is unchanged, and `copy` never satisfies a bind request). Verified with `cargo test --test antspawn` (a new test pins both spellings). `AntSpawnSession::exec` sends no working directory; a bind session's default is `C:\`, so a caller must put absolute paths in `cmd` until `exec` can pass a `cwd`.

Also: `persistant` 0.29.6 to 0.30.2 (0.30.0's break is PostgreSQL becoming its own `persistant-sqlx` feature; we use only `registry`) and `serde_json` 1.0.157, verified with `cargo test --all-features`; the portfolio workflow pin moves to coderipper v0.52.4. ROADMAP W4 and W7 carry the antspawn lane's measurements.
