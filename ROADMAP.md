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
| S1 | `FileStore`/`FileInbox` (flush with `sync_all`) | removed by S3 | - |
| S2 | `BlobStore`/`BlobInbox` over PersistAnt `KeyedBlobs`, hash-checked, torn values fail closed, journal saved beside the snapshot | done | `cargo test --all-features --test blob_store --test blob_inbox` |
| S3 | Retire `FileStore`/`FileInbox` | done | `cargo test --all-features --test blob_store --test blob_inbox --test blob_driver`; durability is PersistAnt 0.29.6 `fs-durable` (`docs/PERSIST-MIGRATION.md` 8) |
| R1 | Workspace record log and resume fold (`RecordLog`, `ResumeFacts`), PersistAnt storage behind the `persistant` feature | done | `cargo test --all-features --test records` |
| R2 | `write_back_recorded`, `recover_unfinished`, `check_resume`, `RecordedWriteBackTool` | done | `cargo test --all-features --test writeback_recorded --test recorded_tool` |
| R3 | A record that survives a power cut: `RegistryBlobs` over a PersistAnt registry backend meeting `durable_records_needs()` | done on Unix only (PersistAnt `fs-durable`; power cuts are PersistAnt's, ext4 in a Hyper-V guest, not ours). Windows is offered nothing; NTFS, macOS, host power loss and the disk cache are unverified | `cargo test --all-features --test records` (the `fs-durable` test is compiled on Unix only) |
| W1 | `ChangeSet` and reviewed write-back (`WriteBackTool`) | done | `cargo test --test changeset --test writeback` |
| W2 | Workspace modes B1 (bind) and B2 (copy-back) as one setting, `Sandbox` trait | done as types and fakes | `cargo test --test workspace` |
| W3 | `AntSpawnSession` client for `spawn session`'s JSON lines (exec, changes, apply, close) and `AntSpawnSandbox` | done against a scripted fake written from AntSpawn's `docs/SESSION-PLAN.md`; **not run against a real `spawn`** | `cargo test --test antspawn` |
| W4 | Run W3 against a real `spawn` and the real account | open | measured by the antspawn lane on the real account (runner redeployed, 2026-12-16; its measurement, not ours): copy and bind both driven as the client does, PASS (opened, exec, changes, apply with `set_hash`, close; bind: protected write refused, no grant after close). Not yet run from this client. Client-visible: the `opened` line says `copy-back` (SESSION-PLAN says `copy`; we accept both); a bind session's default exec cwd is `C:\`, and `exec` sends no cwd, so a caller must pass absolute paths. antspawn keeps its row 25 open |
| W5 | Copy-mode `changes`/`apply` on AntSpawn's CLI protocol; the `set_hash` byte format | done against the scripted fake; **not run against a real `spawn`**. Protocol confirmed final by the antspawn lane 2026-12-11 (`docs/SESSION-PLAN.md`, `src/session_cli.rs` at `c571a8d`); the client recomputes `set_hash`, reads the `opened` line and sends `close` as AntSpawn parses it | `cargo test --test antspawn` |
| W6 | Bridge `Staged` into the write-back tool's `ChangeSet`/`Ask`: `change_set_from_staged`, `write_back_staged` (the person sees AntSpawn's `set_hash`; approved deletes go in `deletes`, other approved held paths in `protected`; `Staged` has no base hashes, so AntSpawn's own conflict check stands in) | done against the scripted fake; **not run against a real `spawn`**; not wired into `WriteBackTool` or the run record (`write_back_recorded` analogue not built) | `cargo test --test stagedwriteback` |
| W8 | A recorded variant of `write_back_staged` (intent before `apply`, done after, as `write_back_recorded`) and a `workspace_writeback` tool over a session | done against the scripted fake: `write_back_staged_recorded`, `StagedWriteBackTool`; **not run against a real `spawn`**; an unfinished staged intent is not judged by `recover_unfinished` (AntSpawn holds the working copy), a person checks the real tree | `cargo test --test stagedwriteback_recorded` |
| W7 | Protected-path and build-script lists for change sets | open | the PM's proposal (`docs/SANDBOX.md` 5.6), not a ruling; AntSpawn's cases are now measured (antspawn lane, 2026-12-15/16): rename, mkdir and `.git` measured 12-15; a crash leaving the grant is reclaimed by reopening the root. Still open: the ruling on the lists |
| W9 | `AntSpawnSession::exec` sent no working directory; a bind session's default is `C:\` (antspawn measurement 2026-12-16) | done | `exec_in(cmd, Some(cwd))` sends a `cwd`; `exec` is unchanged. AntSpawn takes it relative to the session workspace only (absolute, drive letter and `..` are refused, as relayed by pm-ants from antspawn source 7b914af, not re-run); a refusal comes back as an error. Not tested against a real session: the test fake does not apply that rule | `cargo test --test antspawn` |
| W10 | Fresh-eyes trial: a newcomer with the README only, on a git archive of `origin/main` (2026-12-17) | partly done | findings: the README had no quickstart and the repo no `examples/` (now `examples/quickstart.rs`, linked from the README); a `Model` of your own needs a rig provider (`ModelStream` cannot be built from anything else); a provider that reports only `total_tokens` has its total counted by `TokenCap` (`Spent::unsplit`), and a capped run stops when a response reports no usage at all (W11). Path-dependency trial (2026-12-18, `git archive` of `origin/main` f7212c3, a fresh crate, quickstart copied in): it built and printed the answer and the events, 1m54s cold. Friction: the README does not say the example needs `rig-core` and `rig-agent` with `test-utils`, `serde_json` and `tokio` (`macros`, `rt`) beside `agent-loop`; the fresh crate failed to compile until they were added. Not done: a trial by a reader who has not seen the example's source | `cargo run --example quickstart` |
| W11 | What a cap does when a provider reports no usage at all | **closed** by the PM ruling, relayed by pm-ants 2026-12-18 (PM FIX tpyc34-12xo-fo; this lane has not seen it): "a CAPPED run STOPS after the first response that reports no usage, with a clear stop reason (named variant); opt-out by a NAMED driver option for providers known to report nothing" | `StopReason::UsageUnreported`; opt-out `Driver::allow_unreported_usage` (risk: that provider's spend is never counted) | `cargo test --test budget` |
| X1 | Wrap `Model`/`ToolHost`/`ContextPolicy` so rig-core types stop leaking (`docs/WRAP.md`, option C) | done as wrappers over rig's values; a non-rig `Model` cannot build a `ModelStream` yet | `cargo test --test context --test tooldef` |
| X2 | Persist the summary across a resume | done: the host keeps `Driver::summary_cache` and gives it back with `restore_summary`; a cache that no longer matches the transcript is dropped. A crash during a drive loses it (the summary is written again) | `cargo test --test summary` |
| X3 | Architecture declaration (`[architecture]`, 21 components, 4 layers) | done | `docs/ARCHITECTURE.md`; the portfolio CI job (CodeRipper 0.47.5 ARC rules) |

## README headline claims

| Claim (README) | Command that shows it |
|---|---|
| Drives rig-agent's serialisable, sans-I/O run state machine behind our own `Driver`/`Model`/`ToolHost`/`SessionStore` | `cargo test --test mock_loop --test run` (against a mock model, not a live provider) |
| Durable `Inbox`, typed `Event`s, `Hook`s, `ContextPolicy`, idempotency `Journal` | `cargo test --test inbox --test events --test hooks --test context --test journal` |
| Workspace modes and change-set write-back | `cargo test --test workspace --test changeset --test writeback` |
| W12 | verify `AntSpawnSession::exec_in` against a real AntSpawn session (refused and accepted `cwd`); today only fakes were used, one of which applies the relayed rule | open | owner of the session API: the antspawn lane; the run needs the quiet box. The refusal path is tested against a rule-applying fake (relayed rule, not a real session) | `cargo test --test antspawn` |
| Saved sessions are engine-specific | `cargo test --test control` saves and resumes a session (`soft_stop_finishes_the_batch_saves_and_resumes_with_the_queued_message`); the engine-specific format is rig-agent's (`docs/RIG-ASSESSMENT.md`); no test resumes one on another engine, so the "cannot" half is a statement of design, not a test |
| A damaged record is reported as torn, never trusted | `cargo test --all-features --test records` |
| A damaged snapshot fails closed until `BlobStore::clear_torn`; a damaged inbox message is skipped and listed by `BlobInbox::torn` | `cargo test --all-features --test blob_store --test blob_inbox` |
| `BlobStore::save_journal`/`load_journal` keep the journal beside the snapshot | `cargo test --all-features --test blob_store` |
| A record survives a power cut over `fs-durable` (Unix and Windows) at PersistAnt's tested scope | `cargo test --all-features --test records` shows it opens and round-trips; the power cuts are PersistAnt's `matrix/opendal-machine.tsv` (ext4 in a Hyper-V guest; NTFS 3 of 3 in 2 runs; not shown: flush's own effect on NTFS, host power loss, disk cache, ReFS) |
| Early and not published (`publish = false`, version 0.x) | `grep -n 'publish\|^version' Cargo.toml` |

— lane: agent-loop
