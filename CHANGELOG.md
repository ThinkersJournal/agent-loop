# Changelog

## [0.12.3] — feature: HookChain runs several hooks in order

`HookChain` is a `Hook` that holds several hooks and is installed with `Driver::set_hook`. The first `Deny` or `Stop` wins and later hooks are not asked. A patch or a rewrite is what the next hook sees. Every hook is told of a stop. See `docs/HOOKCHAIN.md`.

The root `Cargo.lock` takes proc-macro2 1.0.109 (one package, no `Cargo.toml` change).

## [0.12.2] — dependency-freshness: spikes on rig 0.47.2, goose alpha.15 and rmcp 3.17.0, root Cargo.lock refreshed

The root `Cargo.lock` is refreshed to the newest compatible versions (21 packages, no `Cargo.toml` requirement changes). The three spikes take the newest crates.io versions: `spikes/rig-assess` and `spikes/rig-assess-2` use rig-core and rig-agent 0.47.2 (a pre-1.0 major for the spikes only; the crate itself was already on 0.47.2); `spikes/goose-assess` uses goose-agent, goose-provider-types and goose-providers 0.1.0-alpha.15 and rmcp 3.17.0, with chrono's `clock` feature enabled in the spike because goose-provider-types alpha.15 calls `chrono::Utc::now` without enabling it. Each spike builds with `cargo check --locked --all-targets`; `spikes/rig-assess-2` and its `run-only-proof` also run with `cargo run --locked` (the other two were not run).

`spikes/rig-assess-2` is ported to rig 0.47.2: `prepare_request` takes the prompt and the history separately and returns the request already built, and `AgentRun::entries_of` is a filter over `entries()`. Its printed output on 0.47.2 equals the output on 0.46 except that rig's `Usage` Debug print gains `incomplete_tokens: false` (3 of 128 lines); `spikes/rig-assess-2/run-only-proof` prints the same 4 lines on both. No README or doc line quotes that Usage output.

`spikes/rig-assess-2/extract-run-only.sh` regenerates `vendor/run-only` from the registry crate rig-agent 0.47.2 and writes `vendor/run-only/PROVENANCE.md` (crate, version, registry checksum from the spike's `Cargo.lock`, licence, upstream, the changes the script makes, how to regenerate). The registry crate ships no licence file; the `LICENSE` kept beside the copied source is rig-core 0.47.2's, from the same repository and version. `vendor/` stays gitignored. `ROADMAP.md` gains row D1: re-read the newest rig on or after 2027-01-01, since 0.48.0-rc.3 exists and is not taken while a stable 0.47.2 does.

## [0.12.1] — docs and tests for sub-agents

The README has a **Sub-agents** section with the exact signatures of `SubAgentTool::new`, `Recipe::new`, `PooledCap::capped`, `CountingLedger` and `AgentLedger`, and `examples/subagent.rs` runs a parent that calls `agent_run` and prints the child's events and the pool's spend. `docs/SUBAGENTS.md` lists the test behind each README sentence about sub-agents, and `docs/README-CLAIMS.md` does the same for the rest of the README and lists 21 README claims: 19 have a named test (`tests/readme_claims.rs` and three `compile_fail` doctests are new), 2 are stated and not tested, and the new pins and five existing tests were each checked against a hand-made break. The dev-dependency `tokio` is 1.55.0. `tests/subagent.rs` has a test that the roles text appears in the tool's description only when given. The live antspawn test has no `#[ignore]`: the self-hosted `live-spawn` job runs it against antspawn main `a18161e6` (one green run, 51527528631), the GitHub test job skips it by name, and `tools/check-ignored.py` checks both and that no test is ignored. `docs/MUTATION.md` records a whole-file cargo-mutants run on `src/subagent.rs` and `src/budget.rs` (53 mutants: 42 caught, 1 missed, 10 unviable, 0 timeouts) and the test that closes the one miss.

## [0.12.0] — `SubAgentTool`, `Recipe`, `SpendPool` and `PooledCap`: a run can start a second run as a tool call, and what its tools spent counts toward its token cap

`SubAgentTool` offers one tool, `agent_run { task, role }`: the host's recipe function turns a role into a `Recipe` (model, tools, store, turn limit, token cap) and the call runs a second `Driver` to its end and returns its answer; the model cannot pass a model, a tool list or a limit. The child's session id is `<parent session>/<call id>`, so a repeated call over the same store resumes the saved run. A child's cap is the smaller of its recipe's `token_cap` and what the parent has left, read from the pool (`SpendPool::remaining`, set by `PooledCap::capped`; stale by at most one boundary); a parent with nothing left declines the call without starting the child. A write-back of the child's that a person declined makes the parent's outcome an error (`CountingLedger` and `DeclineCounter` around the child's ledger, `Recipe::declines`; the real project is untouched). A child that stops (its cap, no usage reported) or fails gives an error outcome saying why. `SpendPool` is a shared tally a tool adds a `Spent` to; `PooledCap` wraps a `BudgetPolicy` and asks it about the run's own spend plus the pool at each model-call boundary, so a cap on a run counts what its tools spent; a pool whose lock was poisoned stops the run. A child's spend reaches the pool once, however the child ends. Verified by `tests/subagent.rs` (11), `tests/subagent_decline.rs` (5), `tests/spend_pool.rs` (12) and two unit tests in `src/budget.rs`; `LedgerLine::agent` (a sub-agent's session id; read as `None` from older lines and left out of a line when `None`) and `AgentLedger` name the sub-agent on each audit line; `Event::Child { agent, event }` and `Recipe::events` carry a child's events to a sink wrapped with its session id, and a `Status` does not fold them; `SubAgentTool::at_depth` and `with_max_depth` (default 1) refuse a sub-agent's own `agent_run`. These add a field to a public struct and a variant to a public enum, so the release is breaking. Verified also by `tests/ledger_agent.rs` (6), `tests/subagent_events.rs` (5) and `tests/subagent_depth.rs` (5). `docs/MUTATION.md` has the hand-made mutants the tests catch. `docs/SUBAGENTS.md` describes the design.

## [0.11.0] — **BREAKING**: `Ledger::record` returns a `Result`; a write-back refuses to apply when its audit line cannot be written

`Ledger::record` returns `Result<(), LedgerError>`. A write-back (`write_back`, `write_back_recorded`, `write_back_staged`, `write_back_staged_recorded` and the tools over them) writes a ledger line with outcome `approved` after the person's yes and before the real tree changes; when that line cannot be written the outcome is `WriteBack::Refused`, nothing is applied and no intent is left unfinished. A line that cannot be written after the apply is reported in the new `Recorded::ledger_error` (and as a warning in the tool's result) and does not undo the apply. `FsLedger` appends one JSON line per audit line to a file and calls `sync_all` after each. Verified by `tests/writeback.rs`, `tests/writeback_recorded.rs`, `tests/stagedwriteback.rs` and `tests/fs_ledger.rs`: a ledger that fails at once leaves the real tree unchanged (and the staged session is never sent `apply`), the same call with a working ledger applies, and a ledger that fails only after the apply leaves it applied. `UPGRADING.md` has the entry.

## [0.10.3] — test and docs: public-API policy tests, a Unix `ChildLines` test, examples, design text for sub-agents

Tests for `NetworkPolicy`, `SecretPolicy`, their error types and `FileStamp` through the public API (`tests/policies_public.rs`).

Doc comments: `End::Done` says what its string is; `SessionError`, `Model` and `Sandbox` are described by what they do.

The crate-level docs are rewritten to describe what the crate does now, with a first run as a doctest; `BlobStore::new` is documented.

A workflow, `live-spawn`, runs the live antspawn test on a self-hosted runner (push to main and manual dispatch only), building `spawn` from a pinned antspawn commit.

Examples `writeback` and `persistent`; `docs/SUBAGENTS.md` (design text for sub-agents) and ROADMAP rows S1-S4 and W14; a Unix test that dropping `ChildLines` waits for the child; the mutation ledger gains the `model.rs` and `driver.rs` re-runs and antspawn's second run.

## [0.10.2] — test: the live antspawn test reports as ignored, bounds its wait and checks the host root

`tests/antspawn_live.rs` is now `#[ignore]`d, so a default run reports it as ignored and not as passed; with `--ignored` and `AGENT_LOOP_LIVE_SPAWN` unset it fails. It runs the session on a worker thread and fails after 90 seconds, and it checks that a staged file has not reached the host root and that nothing else is staged. ROADMAP W13 records the antspawn lane's first run of the earlier version (passed, 10.42 s) and the corrected expectation for the mutation run. Dependency floors move to the latest releases: `persistant` 0.30.21 (the lock moves with it, six crates), `futures` 0.3.34, `serde` 1.0.230, `tokio` 1.54.2 (the other three were already locked there). The README and the `src/run.rs` module doc now word "saved sessions are engine-specific" as a design statement (no test resumes a session on another engine). A CI job, `ignored tests are the declared set` (`tools/check-ignored.py`), lists the ignored tests and fails unless they are exactly the live test, so a second `#[ignore]` cannot appear unseen. `docs/HARNESS-ADAPTER.md` gains section 8: the codex app-server and goose method lists, read by name at two commits (soft stop and usage are reachable; no spend-cap method seen). The README names how to resume a saved run (`open` again with the same session id and store); ROADMAP W10 records a third README trial. The antspawn lane's runs against a real `spawn` are recorded (ROADMAP W13, `docs/MUTATION.md`): the live test passed, and of the 7 mutants in `ChildLines` and `open_session` 4 were caught, 1 unviable, 1 timed out (`send`) and 1 survived (`ChildLines::drop`). `docs/MUTATION.md` gains `src/model.rs` (10 mutants: 2 missed, both on `ModelError`; tests added, re-run pending) and the list of 16 public names no test mentions by name.

## [0.10.1] — test: opt-in live test of the antspawn path (W13)

Adds `tests/antspawn_live.rs`: a test of `ChildLines` and `AntSpawnSandbox::open_session` against a real `spawn session`, opt-in by `AGENT_LOOP_LIVE_SPAWN` (unset, it prints a skip line and returns) and never part of default CI. Only the skip path has been run; ROADMAP W13 says so and gives the command. macOS CI: the per-process counter in the real-`fs` test directory names (0.9.3) has held over four CI runs (#67, #68 and main at a5b7b83 and d732f71); the cause of the earlier failure remains probable, not proven.

## [0.10.0] — **BREAKING**: `RunConfig::max_turns` removed

Removed `RunConfig::max_turns`; the turn limit is the argument to `Driver::open`. `tests/maxturns.rs` pins that the `open` argument is the limit. Callers drop the `.max_turns(n)` call from their `RunConfig`; `UPGRADING.md` has the entry.

## [0.9.3] — test: summary-call usage counts toward a token cap, and is tested; mutation ledger, UPGRADING, docs

Adds tests that a summariser's model calls are counted in `Driver::spent()` and can reach a token cap that the main calls alone would not. Dropping the count at the summariser's call site made both new tests fail; dropping it at the main-turn site fails 10 existing budget tests. The `exec_in` refusal fake now also refuses an empty and any colon-bearing `cwd` and returns AntSpawn's observed refusal text. ROADMAP W12 records the antspawn lane's real copy-mode session on Windows (bind, Linux and macOS not run).

`docs/MUTATION.md` starts a mutation ledger: 16 hand-picked mutants across `journal`, `blobstore`, `argtext`, `changeset`, `writeback` and `records` (all caught), and a `cargo mutants` run on 26 files (723 mutants: 60 missed on the first run, 52 given a test and caught on filtered re-runs, 8 not killed and named in the ledger: 2 equivalent by reasoning, 6 in `antspawn`'s process pipe and sandbox that need a real `spawn` and are untested; 3 timeouts in `secretpolicy`, not counted as caught). `hook`'s 5 mutants were all unviable, so it is covered by direct tests and six hand-written mutants instead, and the ledger says what it still lacks. ROADMAP X4 records the open decision on `RunConfig::max_turns` (wire it to the run, or remove it); `Driver::open` carries the turn limit today. `UPGRADING.md` covers the breaking 0.8.0 and 0.9.0. The README names the quickstart's extra dependencies and the `Driver` wiring order (a second, subagent-run trial of the README on 0.9.2; W10), ROADMAP gains rows G1, H1 and E1, and the `toml` and `sha2` floors move to the locked 1.2.3 and 0.11.3.

The README and the rustdoc state which turn limit applies: the `max_turns` argument of `Driver::open` (new `tests/maxturns.rs`: a run of three model calls finishes under `open(.., 3)` and fails under `open(.., 1)` and `open(.., 2)`).

Test fix: the real-`fs` tests in `tests/blob_store.rs` and `tests/records.rs` named their temporary directory from the process id and the clock alone; on macOS CI two of them failed with sequence conflicts (`expected 0, actual 1` and `expected 1, actual 0`), which fits two tests sharing one directory in the same clock tick (probable cause, not proven). Each directory name now also carries a per-process counter.

## [0.9.2] — test: a refused `exec_in` cwd is surfaced, not swallowed or retried

Adds a test fake that applies the `cwd` rule relayed from the antspawn lane (relative to the session workspace only; absolute paths, drive letters and `..` refused) and a test that `exec_in` returns the refusal as an error, sends one request, and does not retry without the `cwd`. The fake follows the relayed rule, not a real session. Two mutants (retry without `cwd`; swallow the refusal) each make the new test fail. ROADMAP W12 records the real-session run as open work.

ROADMAP W10 records the path-dependency trial: a fresh crate on a `git archive` of main builds and runs the quickstart once its example-only dependencies are added; the README does not name them.

## [0.9.1] — feat: `AntSpawnSession::exec_in` runs a command in a chosen directory

`exec_in(cmd, Some(cwd))` sends a `cwd` with the exec request; `exec` is unchanged and still runs in the workspace root. AntSpawn takes `cwd` relative to the session workspace only, so an absolute path, a drive letter or `..` is refused and the refusal is returned as an error; this client does not check the path itself. Tested against a fake that records what is sent and returns an error reply; the fake does not apply AntSpawn's path rule, and no real session was run.

## [0.9.0] — **BREAKING**: a capped run stops when a provider reports no usage (`StopReason::UsageUnreported`, opt-out `Driver::allow_unreported_usage`); a token cap counts a provider's `total_tokens` when input and output are absent (`Spent::unsplit`)

The token cap now also counts a provider's `total_tokens` when it reports no input/output split (`Usage { input: None, output: None }`). A call counts as follows: input and output both reported, they are the spend and a disagreeing total is ignored; only a total, or one counter and a larger total, what the total adds over the counters present is counted in the new `Spent::unsplit` (spend is at least the total); nothing reported, nothing added to the total (the driver stops a capped run on such a response, below). `Spent` gains a public field, so a struct literal of it breaks. Verified with `cargo test --test budget` (12 tests: totals-only, input/output only, all three disagreeing, one counter plus a total, none); eight mutants of the new branch, the driver's hand-off and `total()` all fail it.

A run under a budget now stops (saved, resumable) at the next boundary after the first model response that reports no usage at all, with the new `StopReason::UsageUnreported` (PM ruling, relayed by pm-ants 2026-12-18); `Driver::allow_unreported_usage` opts out for a provider known to report nothing, at the risk that its spend is never counted. Breaking: the new `StopReason` variant (an exhaustive `match` breaks); the option is additive. An uncapped run is unaffected. Verified with `cargo test --test budget` (15 tests; seven mutants of the new branch fail it).

## [0.8.1] — docs: a runnable quickstart example and a README pointer; two findings from the fresh-eyes trial

`examples/quickstart.rs` drives a `Driver` over a scripted model (rig-core test mock) and one tool, with a `TokenCap`; `cargo run --example quickstart` prints the answer and the events. The README links it. Findings recorded in ROADMAP W10: only a rig-backed `Model` can be built, and a provider reporting only `total_tokens` gives unknown spend, so `TokenCap` never stops on it. Verified by running the example.

## [0.8.0] — **BREAKING**: in-run token cap: `BudgetPolicy`, `TokenCap`, `Driver::set_budget`/`spent`; new `Event::BudgetWarning` and `StopReason::Budget`

A host can give a `Driver` a `BudgetPolicy` (`Continue`, `Warn`, `Stop`) and the running total it already spent (`Spent`, tokens in and out as `Option`; unknown is not zero). It is checked only at model-call boundaries that already happen: `Stop` takes the soft-stop path (saved, resumable, `StopReason::Budget`), `Warn` emits `Event::BudgetWarning`. `TokenCap` stops when input plus output reaches the cap. A run can exceed a cap by the call that crossed it plus its tool batch. Nothing is added to saved state: the host keeps `Driver::spent` and passes it back on resume. No money, no price table, no background task. The two new variants break an exhaustive `match` on `Event` or `StopReason`. Verified with `cargo test --test budget` (6 tests against a mock model; stopping a run and resuming it with the carried total; mutants `>=` to `>`, stop-one-late, spent accounting dropped, `total` ignoring output, `add` keeping the first value, the stop reason mapped to `Hook`, the warning not emitted and the carried total ignored all fail it). Breaking, so the gate stamps the second number (pre-1.0).

Also: `persistant` 0.30.2 to 0.30.20 (the crates.io maximum), verified with `cargo test --all-features`.

## [0.7.3] — fix: the `opened` line may name a copy-back workspace `copy` or `copy-back`

`expect_opened` accepted only `copy-back`; AntSpawn's parser takes both spellings, so the client now does too (`bind` is unchanged, and `copy` never satisfies a bind request). Verified with `cargo test --test antspawn` (a new test pins both spellings). `AntSpawnSession::exec` sends no working directory; a bind session's default is `C:\`, so a caller must put absolute paths in `cmd` until `exec` can pass a `cwd`.

Also: `persistant` 0.29.6 to 0.30.2 (0.30.0's break is PostgreSQL becoming its own `persistant-sqlx` feature; we use only `registry`) and `serde_json` 1.0.157, verified with `cargo test --all-features`; the portfolio workflow pin moves to coderipper v0.52.4. ROADMAP W4 and W7 carry the antspawn lane's measurements.

## [0.7.2] — CI

The `deny` job's cargo-deny action is repinned to the fix that restores the Docker action's `--all-features` default (coderipper 0.52.7); the job name, the checks and `deny.toml` are unchanged.

## [0.7.1] — CI

The `deny` job runs cargo-deny from the checksummed release binary of CodeRipper's composite action (cargo-deny 0.20.2, SHA-256 checked, no Docker Hub pull, which throttles) instead of the EmbarkStudios Docker image. The job name, the checks and `deny.toml` are unchanged.

— lane: coderipper

## [0.7.0] — **BREAKING**: `FileStore` and `FileInbox` removed; persistant 0.29.6

`FileStore` and `FileInbox` (`src/file.rs`) are removed, and the crate root no longer exports them. Use `BlobStore` and `BlobInbox` over `RegistryBlobs` opened with `durable_records_needs()` (PersistAnt 0.29.6 `fs-durable`, now offered on Unix and Windows), or over `PersistBlobs` or any `KeyedBlobs`. The `persistant` dependency moves to 0.29.6. Documented limits, as PersistAnt measured them: an NTFS power cut held 3 of 3 cuts in 2 runs with a working control (unflushed data lost 300 of 300); the flush's own effect on NTFS is not shown; host power loss, the disk's cache and ReFS are not covered. Tests: the file-specific tests in `tests/file.rs` are gone (the blob suites in `tests/blob_store.rs` and `tests/blob_inbox.rs` cover the same store and inbox behaviour); the driver resume test is now `tests/blob_driver.rs`, over `MemoryBlobs`.

## [0.6.0] — **BREAKING**: `ToolHost`, `Model` and `ContextPolicy` use our own types

`ToolHost::definitions` returns `Vec<ToolDef>` (was `Vec<Arc<rig_core::completion::ToolDefinition>>`) and
`Model::capabilities` returns `Capabilities` (was `rig_core::completion::ProviderCapabilities`); `docs/WRAP.md`, stage 2.
Build a definition with `ToolDef::new(name, description, parameters)`; a `Model` that wraps a rig model copies the two
capability fields with `Capabilities::with_native_output_tool_composition` and `with_forced_tool_choice_rejected`.
rig's tool annotations have no counterpart: `ToolDef` does not carry them. An empty tool name now fails the drive, before
the model is called. Verified by `tests/tooldef.rs` and the unit test in `src/tooldef.rs`.

`ContextPolicy::shape` takes `&[Message]` and returns `Option<Vec<Message>>` (was rig's `Arc<Message>`). `Message` holds the
engine's message unconverted and exposes `role`, `text`, `tool_calls` and `tool_results`; build one with `Message::system`,
`user` or `assistant`. Verified by `tests/context.rs`.

`Model::stream` takes `ModelRequest` and returns `Result<ModelStream, ModelError>`. A rig-backed `Model` becomes
`Ok(ModelStream::from_rig(model.stream(request.into_rig())?))`. A model that is not rig's cannot yet build a `ModelStream`.

## [0.5.0] — **BREAKING**: `persistant` 0.29.2; records can survive a power cut on Unix; the summary can be kept across a resume

New behind the `persistant` feature: `RegistryBlobs` (`KeyedBlobs` over a PersistAnt registry handle the host opened) and
`durable_records_needs()` (the blob operations used by `RecordLog`, `BlobStore` and `BlobInbox`, at `Durability::Machine`).
PersistAnt's `fs-durable` meets them, on Unix only, at its tested scope (ext4 in a Hyper-V guest); Windows is offered nothing.
`persistant` moves from 0.28.5 to 0.29.2 (with its `registry` feature), which a host that passes a `persistant::blocking::Store`
to `PersistBlobs` has to match. Verified by `tests/records.rs`; the power cuts themselves are PersistAnt's, not run here.

New: `Driver::summary_cache` and `Driver::restore_summary` (`SummaryCache`) let a host keep the summariser's summary beside
the session, so a resumed drive does not write it again. A cache whose messages are no longer the start of the transcript, or
that reaches past the cut, is dropped and the summary is written again (`tests/summary.rs`).

## [0.4.0] — **BREAKING**: rig-agent and rig-core 0.47.2; saved runs from rig 0.46 no longer load

`rig-agent` and `rig-core` move from 0.46.0 to 0.47.2 (CireSnave's standing rule: newest dependencies), with the rest of `Cargo.lock` refreshed. rig 0.47 changed the saved-run format from 5 to 7 and refuses other formats by name, so a snapshot written before this change fails `Driver::open` with `DriverError::Snapshot` ("resume refused: the run is format 5, this rig reads format 7"): finish or discard in-flight runs before upgrading. `src/driver.rs` follows rig's new API: `prepare_request` takes the prompt and returns the whole `CompletionRequest` (`PreparedRequest::request`), and host records are read with `AgentRun::entries()` filtered by kind. Verified: `cargo test --all-features` (every binary `ok`, 0 failed), `cargo clippy --all-features --all-targets -- -D warnings` and `cargo fmt --check` clean. Still fake-only: nothing here ran against a real model provider.

## [0.3.0] — **BREAKING**: `AntSpawnSession` matches AntSpawn's final session protocol; `persistant` raised

- `AntSpawnSession::changes` recomputes AntSpawn's `set_hash` (new `staged_set_hash`) and refuses a file list that does not match it.
- `close` is sent without an `id` and accepts `{"op":"closed"}`. Before, AntSpawn would have refused the line.
- `ChildLines::start` reads the `opened` line `spawn session --root` writes first (new `expect_opened`), so a refusal to open is now an error from `open_session`.
- A reply missing one of its lists is a protocol error, no longer read as empty: an `applied` without `conflicts` no longer counts as written.
- An `error` reply without an `id` is reported as a refusal with its message.
- Dependencies: `persistant` raised from 0.19.0 to 0.28.5 (no code change needed here); `serde_json` 1.0.157 (RUSTSEC-2026-0649/0650); `serde` 1.0.230 (1.0.229 yanked).

Tested against the scripted fake and AntSpawn's pinned `set_hash` vectors (`tests/antspawn.rs`); not run against a real `spawn`.

## [0.2.0] — **BREAKING**: the `persistant` feature needs `persistant` 0.19

The optional dependency `persistant` moves from 0.16.16 to 0.19.0. `PersistBlobs::new` takes a `persistant::blocking::Store`, so a host
using the `persistant` feature must open it with 0.19. No source change was needed here; build, clippy and tests pass with all features.
This crate enables no SQL driver and opens no database, so the 0.19.0 TLS-by-default rule for connection strings does not apply to it.

Also: `HANDOFF.md`, a working note, is no longer tracked; `.gitignore` lists it.

## [0.1.26] — chore: pin the advisory portfolio workflow to coderipper 0.48.1

Moved the `portfolio` job in `.github/workflows/ci.yml` to `ciresnave/coderipper/.github/workflows/portfolio.yml@467fd259d6d062cba4c5683d310f1a6f2b66e763` (CODERIPPER_VERSION 0.48.1). Workflow pin only, no code change; the job stays advisory and is verified by its check result on this PR.

## [0.1.25] — docs: budget governor design note

Adds `docs/BUDGET-GOVERNOR.md`, a design note only (no code): what usage the loop already reports, an in-run token cap that stops through the existing soft-stop path, the fleet cap as the harness adapter's `cost` report plus `SoftStop`, four decisions for the PM, and gap-list rows for the budget governor, the harness adapter and the eval harness. Verified by reading `src/driver.rs`, `src/run.rs`, `src/events.rs` and capant's `docs/AGENT-STACK-GAPS.md` at `origin/main`; nothing was run.

## [0.1.24] — fix: LICENSE-APACHE restored to the canonical Apache-2.0 text

Section 6 now reads "except as required for reasonable and customary use in describing the origin of the Work and reproducing the content of the NOTICE file", as in the canonical text; section 9 heading and the appendix wording also follow it. The file is byte-identical (11358 bytes, git blob d645695) to LICENSE-APACHE in ciresnave/PersistAnt, which the PM named as canonical. The appendix line "Copyright 2026 Eric Evans" returns to the canonical placeholder. Verified by `git diff origin/main -- LICENSE-APACHE` and `git hash-object LICENSE-APACHE`.

## [0.1.23] — write_back_staged_recorded and StagedWriteBackTool, the recorded write-back and the workspace_writeback tool over an AntSpawn session (B1/B2 slice 6)

`write_back_staged_recorded` is `write_back_staged` with the run record kept (`docs/RUN-RECORD.md` 3): a `writeback.intent` naming AntSpawn's `set_hash` and the staged paths is appended before `apply` is sent, and a `writeback.done` after every outcome. It fails closed: if the intent cannot be recorded, `apply` is not sent and the outcome is `Refused`. `StagedWriteBackTool` offers `workspace_writeback` over an `AntSpawnSession` (only in copy-back, not when the policy denies), with or without a record. `write_back_staged` is unchanged in behaviour. Verified with `cargo test --test stagedwriteback_recorded` (7 tests against a scripted fake, not a real `spawn`) and `cargo test --test stagedwriteback`; an unfinished staged intent is not judged by `recover_unfinished`, because AntSpawn holds the working copy.

## [0.1.22] — feat: `write_back_staged`, write-back through an AntSpawn copy-back session (B1/B2 slice 5)

Adds `src/stagedwriteback.rs`: `change_set_from_staged` turns a `Staged` into the `ChangeSet` a person is asked about (holds are this crate's rules plus AntSpawn's own `refused` list; no base hashes, so every `base` is `None`), and `write_back_staged` fetches the changes, asks the `Approver` under AntSpawn's own `set_hash`, and sends `apply` with exactly the approved deletes (`deletes`) and other approved held paths (`protected`). A held path not approved by name sends no `apply`; a bind session and `WritePolicy::Deny` are refused before anything is sent; a conflict or refusal AntSpawn reports comes back as `ApplyError::Conflict` (both hashes `None`) or `ApplyError::Refused`. Ledger lines match `write_back`. `changeset::plain` and `holds_for` become `pub(crate)`. Declares the `stagedwriteback` component (adapter, extensions layer) in `.coderipper.toml`. Verified by 11 tests in `tests/stagedwriteback.rs` against a scripted fake written from AntSpawn's `docs/SESSION-PLAN.md`: **not run against a real `spawn`**, and not wired into `WriteBackTool` or the run record.

## [0.1.21] — docs: `ROADMAP.md` added

Adds `ROADMAP.md`: every row either done, naming the `cargo test` command that shows it, or open, naming its blocker, plus a table of each README headline claim with the command that shows it. Written at 225e369 after `cargo test --all-features` passed with exit 0 (every test binary `ok`, 0 failed, 0 ignored). No code change. Rows cite test files by name; whether a given test exercises the whole claim in its row was not audited test by test.

## [0.1.20] — chore: portfolio workflow pinned to CodeRipper 0.47.5

`.github/workflows/ci.yml` now calls `ciresnave/coderipper/.github/workflows/portfolio.yml` at `c72a6e03479d914de8ea8a73609ba73e93a0de92` (was `33cc3b7e4ab9305b5244092842fc7f6f6b686983`), which installs CodeRipper 0.47.5. The rule-id migration tool (`tools/migrate-rule-ids.py` at coderipper `c72a6e0`) reports "nothing to migrate": `.coderipper.toml` has no `check =` or `blocking =` entries and no workflow passes `--skip-rule`. No code change. The 0.47.5 portfolio job failed on `EFX-001 not run` (no component tagged `pure`), so `.coderipper.toml` now says `[architecture] none = ["pure", "composition"]`: no component is declared pure, and the library has no composition root in `src/`. That replaces the placeholder `[architecture.composition] roots = ["examples"]` (no such directory), which `none = ["composition"]` makes redundant (the 0.43.77 changelog calls an input both listed and declared a configuration error; not tested here).

## [0.1.19] — feat: `AntSpawnSession`, a client for `spawn session`'s JSON lines (exec, changes, apply, close) and `AntSpawnSandbox`

Slice 4 of the B1/B2 workspace modes. `AntSpawnSession<L: Lines>` speaks the lines in AntSpawn's `docs/SESSION-PLAN.md` (at `3c9461b`): `exec` (base64 output decoded), `changes` (the staged set with AntSpawn's own `set_hash`), `apply` (sends only the `deletes`/`protected` paths the caller passes; `Applied::written` is true only with nothing refused or in conflict), `close`. `changes` and `apply` are never sent for a bind session. `ChildLines` runs a real `spawn session` child and closes its input on drop; `AntSpawnSandbox` implements `Sandbox` over it. Adds the `base64` dependency. Verified by 7 tests against a scripted fake whose replies are written from the docs: **not run against the real account or a real `spawn` binary**. Bridging a `Staged` into the write-back tool's `ChangeSet` and `Ask` is not done.

## [0.1.18] — `[architecture]` declaration; `ToolOutcome` moved to `src/hook.rs`

Adds the `[architecture]` table to `.coderipper.toml` (21 components, 4 layers, no waivers) and `docs/ARCHITECTURE.md` with the disposition of the census findings. Breaks the `driver` <-> `hook` cycle (MOD-002) by defining `ToolOutcome` in `src/hook.rs` and re-exporting it from `src/driver.rs`; no public path changes. Repins the portfolio workflow in `.github/workflows/ci.yml` from coderipper 30e012b7 to 33cc3b7 (0.43.49), the first pin that parses `[architecture]`. Declares the volatile namespaces (`rig_agent`, `rig_core`, `persistant`, `opendal`), marks the policy components stable, and sets an `api_budget` so ARC-003 and ARC-006 run. Verified: `cargo test` and coderipper 0.43.20 ARC-001/002 and MOD-002 after the change.

## [0.1.17] — changelog fragments adopted

Pull requests no longer edit `CHANGELOG.md`, a `Cargo.toml` version or `Cargo.lock`: each adds one `changelog.d/<topic>.md` fragment (format in `changelog.d/README.md`) and the gate stamps the version it allocates with `tools/stamp-version.py`. Adds the portfolio fragment-stamp kit unchanged (`tools/stamp-version.py`, `tools/check-fragment.py`) and the `Changelog fragment` workflow (`.github/workflows/changelog-fragment.yml`) that fails a PR with no fragment or with two. Verified with `python tools/stamp-version.py 0.1.16 --dry-run` on this branch.

## [0.0.0] - baseline created by the stamp kit

No earlier entries were written.
