# agent-loop roadmap

State: every other row was first measured at `origin/main` 225e369 (0.1.20, 2026-11-16); the whole suite, with W6's tests, was re-run on the W6 branch: `cargo test --all-features` exit 0, every binary `ok`, 0 failed, 0 ignored; clippy `-D warnings` and `cargo doc` clean.
A "done" row names the command that shows it; an "open" row names what it waits on. "Done" means built and tested against our own fakes
unless the row says otherwise: nothing here has run against a real model provider, a real `spawn` binary or the real AntSpawn account.

Ruled by CireSnave 2026-11-06 (board 373 Q2), verbatim: *"373: B1 and B2.  I'd like the ability to do either one.  Lets build both and make it easy to choose one or the other."* B3 is not built (`docs/SANDBOX.md` 6.2).

| Row | What | Status | Test / command, or blocker |
|---|---|---|---|
| L1 | `Driver` over `Model`, `ToolHost`, `SessionStore` on rig-agent's run state machine; `Run`/`RunConfig` are our types | done | `cargo test --test mock_loop --test run` |
| L2 | Soft stop, inject, resume (`control`) | done | `cargo test --test control` |
| L3 | Typed `Event`s | done | `cargo test --test events` |
| L4 | `Hook`s (tool and model decisions, stop reasons) | done | `cargo test --test hooks` |
| L5 | `ContextPolicy` and the run summary | done | `cargo test --test context --test summary` |
| L6 | Idempotency `Journal` | done | `cargo test --test journal` |
| L7 | Durable `Inbox` (`MemoryInbox`) | done | `cargo test --test inbox` |
| P1 | `PathPolicy`, `CommandPolicy` (`[[path]]` rules with `match`/`not_match` examples checked at load) | done | `cargo test --test pathpolicy --test commandpolicy` |
| P2 | `NetworkPolicy`, `SecretPolicy` (unit tests in `src/networkpolicy.rs`, `src/secretpolicy.rs`) | done | `cargo test --lib` |
| P3 | Allow/Ask decisions that need a human: the consent channel | open | blocked on OverMind (`docs/SANDBOX.md` 6.4: a "tool call" consent kind is a closed-set change); the host must call `check_resume` |
| S1 | `FileStore`/`FileInbox` (flush with `sync_all`) | done, power-cut behaviour not tested | `cargo test --test file` |
| S2 | `BlobStore`/`BlobInbox` over PersistAnt `KeyedBlobs`, hash-checked, torn values fail closed, journal saved beside the snapshot | done | `cargo test --all-features --test blob_store --test blob_inbox` |
| S3 | Retire `FileStore`/`FileInbox` | blocked | PM ruling 2026-12-14: both stay until PersistAnt has `Machine` durability on Windows (`docs/PERSIST-MIGRATION.md` 7, 8) |
| R1 | Workspace record log and resume fold (`RecordLog`, `ResumeFacts`), PersistAnt storage behind the `persistant` feature | done | `cargo test --all-features --test records` |
| R2 | `write_back_recorded`, `recover_unfinished`, `check_resume`, `RecordedWriteBackTool` | done | `cargo test --all-features --test writeback_recorded --test recorded_tool` |
| R3 | A record that survives a power cut: `RegistryBlobs` over a PersistAnt registry backend meeting `durable_records_needs()` | done on Unix only (PersistAnt `fs-durable`; power cuts are PersistAnt's, ext4 in a Hyper-V guest, not ours). Windows is offered nothing; NTFS, macOS, host power loss and the disk cache are unverified | `cargo test --all-features --test records` (the `fs-durable` test is compiled on Unix only) |
| W1 | `ChangeSet` and reviewed write-back (`WriteBackTool`) | done | `cargo test --test changeset --test writeback` |
| W2 | Workspace modes B1 (bind) and B2 (copy-back) as one setting, `Sandbox` trait | done as types and fakes | `cargo test --test workspace` |
| W3 | `AntSpawnSession` client for `spawn session`'s JSON lines (exec, changes, apply, close) and `AntSpawnSandbox` | done against a scripted fake written from AntSpawn's `docs/SESSION-PLAN.md`; **not run against a real `spawn`** | `cargo test --test antspawn` |
| W4 | Run W3 against a real `spawn` and the real account | open | blocked on CireSnave (the account) and AntSpawn |
| W5 | Copy-mode `changes`/`apply` on AntSpawn's CLI protocol; the `set_hash` byte format | done against the scripted fake; **not run against a real `spawn`**. Protocol confirmed final by the antspawn lane 2026-12-11 (`docs/SESSION-PLAN.md`, `src/session_cli.rs` at `c571a8d`); the client recomputes `set_hash`, reads the `opened` line and sends `close` as AntSpawn parses it | `cargo test --test antspawn` |
| W6 | Bridge `Staged` into the write-back tool's `ChangeSet`/`Ask`: `change_set_from_staged`, `write_back_staged` (the person sees AntSpawn's `set_hash`; approved deletes go in `deletes`, other approved held paths in `protected`; `Staged` has no base hashes, so AntSpawn's own conflict check stands in) | done against the scripted fake; **not run against a real `spawn`**; not wired into `WriteBackTool` or the run record (`write_back_recorded` analogue not built) | `cargo test --test stagedwriteback` |
| W8 | A recorded variant of `write_back_staged` (intent before `apply`, done after, as `write_back_recorded`) and a `workspace_writeback` tool over a session | done against the scripted fake: `write_back_staged_recorded`, `StagedWriteBackTool`; **not run against a real `spawn`**; an unfinished staged intent is not judged by `recover_unfinished` (AntSpawn holds the working copy), a person checks the real tree | `cargo test --test stagedwriteback_recorded` |
| W7 | Protected-path and build-script lists for change sets | open | the PM's proposal (`docs/SANDBOX.md` 5.6), not a ruling; also AntSpawn's unmeasured cases (rename or mkdir in a denied path, junction `.git`, a crash leaving the grant) |
| X1 | Wrap `Model`/`ToolHost`/`ContextPolicy` so rig-core types stop leaking (`docs/WRAP.md`, option C) | stages 1 and 2 done; stage 3 open | stage 3 (our `Message`, request, stream, error, `RigModel`) starts with a lossless round-trip test |
| X2 | Persist the summary across a resume | done: the host keeps `Driver::summary_cache` and gives it back with `restore_summary`; a cache that no longer matches the transcript is dropped. A crash during a drive loses it (the summary is written again) | `cargo test --test summary` |
| X3 | Architecture declaration (`[architecture]`, 21 components, 4 layers) | done | `docs/ARCHITECTURE.md`; the portfolio CI job (CodeRipper 0.47.5 ARC rules) |

## README headline claims

| Claim (README) | Command that shows it |
|---|---|
| Drives rig-agent's serialisable, sans-I/O run state machine behind our own `Driver`/`Model`/`ToolHost`/`SessionStore` | `cargo test --test mock_loop --test run` (against a mock model, not a live provider) |
| Durable `Inbox`, typed `Event`s, `Hook`s, `ContextPolicy`, idempotency `Journal` | `cargo test --test inbox --test events --test hooks --test context --test journal` |
| Workspace modes and change-set write-back | `cargo test --test workspace --test changeset --test writeback` |
| Saved sessions are engine-specific | `cargo test --test control` saves and resumes a session (`soft_stop_finishes_the_batch_saves_and_resumes_with_the_queued_message`); the engine-specific format is rig-agent's (`docs/RIG-ASSESSMENT.md`); no test resumes one on another engine, so the "cannot" half is a statement of design, not a test |
| A damaged record is reported as torn, never trusted | `cargo test --all-features --test records` |
| A damaged snapshot fails closed until `BlobStore::clear_torn`; a damaged inbox message is skipped and listed by `BlobInbox::torn` | `cargo test --all-features --test blob_store --test blob_inbox` |
| `BlobStore::save_journal`/`load_journal` keep the journal beside the snapshot | `cargo test --all-features --test blob_store` |
| `FileStore`/`FileInbox` flush with `sync_all` | `cargo test --test file` shows round trips; it does not show a power cut (the README says "not power-cut tested") |
| A record survives a power cut on Unix over `fs-durable` only, at PersistAnt's tested scope | `cargo test --all-features --test records` on Unix shows it opens and round-trips; the power cuts are PersistAnt's `matrix/opendal-machine.tsv`, row R3 |
| Early and not published (`publish = false`, version 0.x) | `grep -n 'publish\|^version' Cargo.toml` |

— lane: agent-loop
