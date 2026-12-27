# Mutation ledger

**Method of the table below: hand-picked, not a `cargo mutants` run.** 16 mutants are not a mutation run of the crate. The `cargo mutants` section further down is the run, file by file (jobs 1, cargo-mutants' own copy of the tree and target directory, through `tools/build-slot.py`), with caught, missed, unviable and timeout counts by name; it is filled in as each file finishes and says so for files not yet run.

What this is: hand-picked single-site mutants, each applied to a copy of one source file, run against the tests named, then the file is restored from a backup (never `git checkout`). A mutant is **caught** when at least one named test fails with the mutation applied and the crate still compiles; **survived** when all named test binaries pass. Not exhaustive: one or a few mutants per file, chosen by what would hurt most if it silently broke. A caught row proves those tests react to that line; it does not prove the file is fully tested.

Method per row: the anchor text occurs exactly once in the file (the script refuses otherwise, so a mutation that never applied cannot read as "caught"); `cargo test -j 1` through `tools/build-slot.py`; a separate `CARGO_TARGET_DIR` (`jobs` and `target-dir` below). Positive control: every row that failed names the tests that failed, so the mutation took effect and the harness reads failures.

| Field | Value |
|---|---|
| Base | `origin/main` 2ee48d7 (0.9.2) plus the tests of this PR |
| Date | 2026-12-18 |
| jobs | 1 (`cargo test -j 1`, one build slot) |
| target-dir | a private directory under the lane's scratchpad (not the project's `target/`) |
| Harness | a throwaway Python script, not committed; the mutants below are its whole input |

## Results

| File | Mutation | Tests run | Result |
|---|---|---|---|
| `src/journal.rs` | hit not counted | `cargo test --test journal` | caught by `journal_round_trips_errors_too`, `journal_stops_the_repeat_across_a_restart` |
| `src/journal.rs` | outcome never recorded | `cargo test --test journal` | caught by `journal_round_trips_errors_too`, `journal_stops_the_repeat_across_a_restart` |
| `src/journal.rs` | keyed by tool name, not call id | `cargo test --test journal` | caught by `journal_round_trips_errors_too`, `journal_stops_the_repeat_across_a_restart` |
| `src/journal.rs` | from_json drops the saved journal | `cargo test --test journal` | caught by `journal_round_trips_errors_too`, `journal_stops_the_repeat_across_a_restart` |
| `src/blobstore.rs` | conflict vs damaged-snapshot choice inverted | `cargo test --test blob_store` | caught by `a_damaged_newest_snapshot_falls_back_and_a_damaged_claim_fails_closed_until_cleared`, `a_new_session_over_leftover_damage_is_refused_not_overwritten`, `of_two_writers_that_read_the_same_sequence_the_second_is_refused` |
| `src/blobstore.rs` | clear_torn also deletes the newest verified | `cargo test --test blob_store` | caught by `a_damaged_newest_snapshot_falls_back_and_a_damaged_claim_fails_closed_until_cleared`, `the_journal_is_kept_per_sequence_the_newest_two_survive_and_a_damaged_one_is_skipped` |
| `src/blobstore.rs` | journal pruning keeps one fewer | `cargo test --test blob_store` | caught by `the_journal_is_kept_per_sequence_the_newest_two_survive_and_a_damaged_one_is_skipped` |
| `src/argtext.rs` | object keys not collected | `cargo test --lib` | caught by `secretpolicy::tests::found_in_values_and_keys_at_any_depth_and_the_reason_names_no_value` |
| `src/changeset.rs` | plain() no longer refuses a drive letter | `cargo test --test changeset --lib` | caught by `bad_paths_are_refused_and_cannot_be_approved` |
| `src/changeset.rs` | unchanged files reported, changed ones skipped | `cargo test --test changeset` | caught by `a_changed_real_file_is_a_conflict_and_nothing_is_written`, `a_failed_write_reports_what_was_applied_and_deletes_wait_until_after_writes`, `diff_finds_add_modify_delete_and_skips_unchanged` (+3 more) |
| `src/changeset.rs` | conflict check inverted | `cargo test --test changeset --test writeback` | caught by `a_changed_real_file_is_a_conflict_and_nothing_is_written`, `a_delete_conflicts_if_the_real_file_changed`, `a_failed_write_reports_what_was_applied_and_deletes_wait_until_after_writes` (+3 more) |
| `src/changeset.rs` | unapproved held change passes, approved one refused | `cargo test --test changeset --test writeback` | caught by `a_delete_conflicts_if_the_real_file_changed`, `a_failed_write_reports_what_was_applied_and_deletes_wait_until_after_writes`, `protected_deletes_and_build_scripts_are_held_until_approved_by_name` |
| `src/changeset.rs` | set-hash check inverted | `cargo test --test changeset --test writeback` | caught by `a_changed_real_file_is_a_conflict_and_nothing_is_written`, `a_delete_conflicts_if_the_real_file_changed`, `a_failed_write_reports_what_was_applied_and_deletes_wait_until_after_writes` (+3 more) |
| `src/writeback.rs` | deny policy inverted | `cargo test --test writeback` | caught by `a_conflict_is_reported_and_ledgered`, `an_empty_set_does_not_ask`, `an_unapproved_held_path_fails_and_writes_nothing` (+4 more) |
| `src/records.rs` | record hash not checked | `cargo test --test records --lib` | caught by `a_torn_value_is_reported_and_never_trusted` |
| `src/records.rs` | first torn site: damaged value silently skipped | `cargo test --test records --lib` | caught by `a_torn_value_is_reported_and_never_trusted`, `damage_and_records_this_version_cannot_read_are_reported_in_the_facts` |

## Recorded elsewhere (not re-run here)

- `src/budget.rs` and the usage counting in `src/driver.rs`: 8 mutants (0.8.0), 7 (0.9.0, totals), 7 (0.9.0, unreported stop), and 2 for the summariser site (this PR): see `CHANGELOG.md` 0.8.0, 0.9.0 and `changelog.d/summariser-usage.md`.
- `src/antspawn.rs`: `expect_opened` spelling (0.7.3) and the `exec_in` cwd (0.9.1, 0.9.2).

## `cargo mutants` run (cargo-mutants 27.1.0, 2026-12-18)

This is the mutation run, as opposed to the hand-picked rows above. One file per run, `-j 1`, `--all-features`, through `tools/build-slot.py --big`, cargo-mutants' own copy of the tree and its own target directory (not the project's `target/`). Each run tests the whole suite per mutant. The box was busy, so times are long. Base: `origin/main` 2ee48d7 plus this PR's tests as they were at the start of each run; the tests added after the first run are named below. "Unviable" means the mutant did not compile; a "timeout" means the mutant made a test hang and counts as detected only in the sense that the suite did not pass: it is listed by name.

| File | Mutants | Caught | Missed | Unviable | Timeouts |
|---|---|---|---|---|---|
| `src/stagedwriteback.rs` | 23 | 16 | 0 | 7 | 0 |
| `src/networkpolicy.rs` | 37 | 28 | 6 | 3 | 0 |
| `src/pathpolicy.rs` | 24 | 20 | 1 | 3 | 0 |
| `src/commandpolicy.rs` | 45 | 38 | 4 | 3 | 0 |
| `src/secretpolicy.rs` | 26 | 21 | 0 | 2 | 3 |
| `src/blobinbox.rs` | 33 | 31 | 0 | 2 | 0 |
| `src/workspace.rs` | 15 | 11 | 2 | 2 | 0 |
| `src/driver.rs` | 83 | 50 | 13 | 20 | 0 |
| `src/context.rs` | 9 | 7 | 1 | 1 | 0 |
| `src/control.rs` | 16 | 10 | 2 | 4 | 0 |
| `src/store.rs` | 11 | 11 | 0 | 0 | 0 |
| `src/inbox.rs` | 19 | 6 | 2 | 11 | 0 |
| `src/hook.rs` | 5 | 0 | 0 | 5 | 0 |
| `src/events.rs` | 12 | 10 | 1 | 1 | 0 |
| `src/run.rs` | 10 | 10 | 0 | 0 | 0 |
| `src/message.rs` | 13 | 5 | 0 | 8 | 0 |
| `src/tooldef.rs` | 5 | 3 | 0 | 2 | 0 |
| `src/names.rs` | 8 | 4 | 4 | 0 | 0 |
| `src/writeback.rs` | 34 | 24 | 0 | 10 | 0 |
| `src/changeset.rs` | 61 | 53 | 4 | 4 | 0 |
| `src/records.rs` | 78 | 70 | 3 | 5 | 0 |
| `src/blobstore.rs` | 63 | 57 | 3 | 3 | 0 |
| `src/journal.rs` | 11 | 6 | 1 | 4 | 0 |
| `src/antspawn.rs` | 61 | 39 | 13 | 9 | 0 |
| `src/budget.rs` | 17 | 15 | 0 | 2 | 0 |
| `src/argtext.rs` | 4 | 4 | 0 | 0 | 0 |
| `src/model.rs` | 10 | 2 | 2 | 6 | 0 |

### Missed, by name, and what was done

- `src/networkpolicy.rs:80:17: replace && with || in Pattern::parse`
- `src/networkpolicy.rs:79:17: replace && with || in Pattern::parse`
- `src/networkpolicy.rs:80:60: replace || with && in Pattern::parse`
- `src/networkpolicy.rs:83:27: replace match guard valid(rest) with true in Pattern::parse`
- `src/networkpolicy.rs:84:21: replace match guard valid(p) with true in Pattern::parse`
- `src/networkpolicy.rs:173:37: delete ! in NetworkPolicy::from_toml`
- `src/pathpolicy.rs:40:9: replace <impl std::fmt::Display for PathPolicyError>::fmt -> std::fmt::Result with Ok(Default::default())`
- `src/commandpolicy.rs:41:9: replace <impl std::fmt::Display for CommandPolicyError>::fmt -> std::fmt::Result with Ok(Default::default())`
- `src/commandpolicy.rs:89:5: replace program_name -> String with String::new()`
- `src/commandpolicy.rs:89:5: replace program_name -> String with "xyzzy".into()`
- `src/commandpolicy.rs:104:72: replace == with != in is_assignment`
- `src/workspace.rs:62:9: replace <impl fmt::Display for PolicyError>::fmt -> fmt::Result with Ok(Default::default())`
- `src/workspace.rs:203:9: replace <impl fmt::Display for SandboxError>::fmt -> fmt::Result with Ok(Default::default())`

- `src/driver.rs:233:39: replace || with && in Driver<M, T, S>::summarise_context`
- `src/driver.rs:233:28: replace + with * in Driver<M, T, S>::summarise_context`
- `src/driver.rs:270:27: replace match guard Arc::ptr_eq(last, &prompt) || **last == *prompt with true in Driver<M, T, S>::summarise_context`
- `src/driver.rs:270:54: replace || with && in Driver<M, T, S>::summarise_context`
- `src/driver.rs:270:64: replace == with != in Driver<M, T, S>::summarise_context`
- `src/driver.rs:278:37: replace - with + in Driver<M, T, S>::summarise_context`
- `src/driver.rs:278:37: replace - with / in Driver<M, T, S>::summarise_context`
- `src/driver.rs:344:27: replace match guard Arc::ptr_eq(last, &prompt) || **last == *prompt with true in Driver<M, T, S>::shape_context`
- `src/driver.rs:344:54: replace || with && in Driver<M, T, S>::shape_context`
- `src/driver.rs:344:64: replace == with != in Driver<M, T, S>::shape_context`
- `src/driver.rs:506:46: replace + with * in Driver<M, T, S>::drive_steps`
- `src/driver.rs:701:64: replace + with - in splice_injected`
- `src/driver.rs:701:64: replace + with * in splice_injected`
- `src/context.rs:40:29: replace + with * in <impl ContextPolicy for KeepRecent>::shape`
- `src/control.rs:57:9: replace RunControl::stop_requested -> bool with true`
- `src/control.rs:57:9: replace RunControl::stop_requested -> bool with false`

Each missed mutant got a test: `src/networkpolicy.rs` tests for host validation and for empty allow/deny lists; `tests/pathpolicy.rs`, `tests/commandpolicy.rs` and `tests/workspace.rs` for error text, program names (`svn push` is not `git push`; path, case and `.exe`/`.cmd`/`.bat`/`.com` of the same program are) and assignment prefixes (`1A=x`, `a-b=x` and `=x` are not assignments). The unmutated code already behaved as these tests require; what was missing was a test that fails when the code does not.

Fourth batch (the eight files that first had hand-picked rows only: `writeback`, `changeset`, `records`, `blobstore`, `journal`, `antspawn`, `budget`, `argtext`; 24 missed):

- `src/changeset.rs:114:9: replace || with && in holds_for`
- `src/changeset.rs:122:9: replace || with && in holds_for`
- `src/changeset.rs:121:33: replace && with || in holds_for`
- `src/changeset.rs:234:9: replace <impl fmt::Display for ApplyError>::fmt -> fmt::Result with Ok(Default::default())`
- `src/records.rs:196:54: replace && with || in ResumeFacts::is_intact`
- `src/records.rs:196:30: replace && with || in ResumeFacts::is_intact`
- `src/records.rs:207:26: replace match guard e.v == FORMAT with true in ResumeFacts::fold`
- `src/blobstore.rs:243:21: replace > with == in <impl SessionStore for BlobStore<B>>::save`
- `src/blobstore.rs:243:21: replace > with < in <impl SessionStore for BlobStore<B>>::save`
- `src/blobstore.rs:243:21: replace > with >= in <impl SessionStore for BlobStore<B>>::save`
- `src/journal.rs:45:9: replace Journal<H>::hits -> usize with 1`
- `src/antspawn.rs:52:9: replace <impl fmt::Display for SessionError>::fmt -> fmt::Result with Ok(Default::default())`
- `src/antspawn.rs:98:9: replace Staged::is_empty -> bool with false`
- `src/antspawn.rs:98:59: replace && with || in Staged::is_empty`
- `src/antspawn.rs:98:31: replace && with || in Staged::is_empty`
- `src/antspawn.rs:215:65: replace && with || in AntSpawnSession<L>::call`
- `src/antspawn.rs:283:33: replace || with && in AntSpawnSession<L>::changes`
- `src/antspawn.rs:368:5: replace expect_op -> Result<(), SessionError> with Ok(())`
- `src/antspawn.rs:459:9: replace <impl Lines for ChildLines>::send -> Result<(), String> with Ok(())`
- `src/antspawn.rs:468:9: replace <impl Lines for ChildLines>::recv -> Result<Option<String>, String> with Ok(None)`
- `src/antspawn.rs:468:9: replace <impl Lines for ChildLines>::recv -> Result<Option<String>, String> with Ok(Some(String::new()))`
- `src/antspawn.rs:468:9: replace <impl Lines for ChildLines>::recv -> Result<Option<String>, String> with Ok(Some("xyzzy".into()))`
- `src/antspawn.rs:480:9: replace <impl Drop for ChildLines>::drop with ()`
- `src/antspawn.rs:504:9: replace <impl Sandbox for AntSpawnSandbox>::open_session -> Result<(), SandboxError> with Ok(())`

Tests added: which names are protected and which are build scripts, class by class, and the text of `ApplyError` (`tests/changeset.rs`); a hash-valid record in another format version is unknown even when its body is readable, and any one kind of damage makes the records not intact (`tests/records.rs`); a caller whose expected sequence is a damaged snapshot is refused and nothing is written over it (`tests/blob_store.rs`); `Journal::hits` counts replays (`tests/journal.rs`); `SessionError` text, an empty staged set, a reply with a wrong or missing id, a reply to the wrong operation, a `set_hash` that is not 64 hex digits, and a `spawn` that does not exist (`tests/antspawn.rs`). Filtered re-runs: `journal` 2 of 2 caught; `changeset` (`holds_for`, `ApplyError`) 17 caught 1 unviable; `records` (`is_intact`, `fold`) 11 caught 1 unviable; `blobstore` (`save`) 25 caught, 1 missed; `antspawn` (the functions with misses, without `ChildLines`) 36 caught 7 unviable. `writeback`, `budget` and `argtext` missed nothing.

**Not killed from this batch (7):**
- `src/blobstore.rs:243:21`, `>` with `>=` in `expected > 0 && newest unverified`: equivalent by reasoning. With `expected == 0` the check before it (`max != expected`) has already shown the store holds no blob, so there is no newest blob to be unverified; the extra case `>=` adds cannot occur. My reading of the code, not a proof.
- `src/antspawn.rs` `ChildLines::send`, `ChildLines::recv` (three mutants: `Ok(None)`, `Ok(Some(String::new()))`, `Ok(Some("xyzzy"))`) and `ChildLines::drop`: the real pipe to a `spawn session` child process. **Not tested**: it needs a real or stand-in `spawn` process, and no test here starts one. The antspawn lane's real run on 2026-12-18 (ROADMAP W12) drove `spawn session` directly, not through `ChildLines`.
- `src/antspawn.rs:504` `AntSpawnSandbox::open_session` returning `Ok(())`: the failure path (`spawn` not found) is now tested; the success path needs the same real process. **Not tested.**

Third batch (`inbox`, `events`, `names`, 7 missed):

- `src/inbox.rs:31:9: replace <impl std::fmt::Display for InboxError>::fmt -> std::fmt::Result with Ok(Default::default())`
- `src/inbox.rs:71:16: replace += with *= in <impl Inbox for MemoryInbox>::append`
- `src/events.rs:142:34: replace += with *= in Status::apply`
- `src/names.rs:16:70: replace || with && in encode`
- `src/names.rs:16:57: replace || with && in encode`
- `src/names.rs:16:62: replace == with != in encode`
- `src/names.rs:16:75: replace == with != in encode`

Tests added: `MemoryInbox` ids count up from 1 per session and `InboxError` says what it is (`tests/inbox.rs`); `Status::model_calls` counts one per call (`tests/events.rs`); `names::encode` keeps lowercase letters, digits, `-` and `_` and percent-encodes everything else, tested class by class (unit test in `src/names.rs`). Filtered re-runs of the three whole files: `names` 8 mutants 8 caught; `inbox` 19 mutants 8 caught 11 unviable; `events` 12 mutants 11 caught 1 unviable. `hook`: 5 mutants, all unviable (the types do not implement `Default`), so nothing was tested there; `lib` has no mutants (re-exports only). `store`, `run`, `message` and `tooldef`: nothing missed.

Second batch (`driver`, `context`, `control`, 16 missed). Tests added: `RunControl::stop_requested` follows `stop_soft`; an injected message sits after the first prompt, in the order given, and before the later tool call (`tests/control.rs`); `KeepRecent` with no head and a short transcript changes nothing; a policy may return an equal copy of the prompt; a policy that drops a later turn's prompt but keeps older messages is refused with the prompt message (`tests/context.rs`); the exact `dropped`/`kept` of each `Compacted` after a summary (`tests/summary.rs`). Filtered re-runs: `control` and `context` all caught; `driver` (`summarise_context`, `shape_context`, `drive_steps`, `splice_injected`): 48 mutants, 28 caught, 14 unviable, **6 missed**, then `shape_context` alone after the last test: 10 mutants, 6 caught, 4 unviable, 0 missed.

**`summarise_context` survivors (5 after the second batch), re-examined:** four are now killed by tests in `tests/summary.rs`, confirmed by a filtered re-run (`-F summarise_context`: 22 mutants, 17 caught, 4 unviable, 1 missed).
- `:270` guard replaced with `true`, and `==` with `!=`: killed by a summariser with `tail: 0`, which puts the cut at the end of the transcript so the summary would replace the prompt; the drive refuses it with "summariser dropped the turn's prompt (it must stay last)". The check is reachable, not dead.
- `:233` `+` with `*` and `||` with `&&` in `len <= head + tail || start <= head`: killed by two configurations in which pairing moves the cut past `head` while the transcript is no longer than `head + tail` (head 2, tail 3 on a 5-message call; head 2, tail 1 on a 3-message call): the original sends the transcript whole, the mutants make a summary call.
- **Not killed, and equivalent by reasoning:** `src/driver.rs:270:54`, `||` with `&&` in `Arc::ptr_eq(last, &prompt) || **last == *prompt`. The last message of the shaped transcript is either the prompt's own `Arc` (then pointer equality implies equality, so `&&` gives the same answer) or the summary message (then both operands are false). So no input separates them. This is my reading of the code, not a proof.

### Timeouts, by name (secretpolicy)

- `src/secretpolicy.rs:85:26: replace + with * in mentions`
- `src/secretpolicy.rs:93:22: replace + with - in mentions`
- `src/secretpolicy.rs:93:22: replace + with * in mentions`

Each made the suite exceed cargo-mutants' timeout (auto-set to 50 s); the cause was not examined. A timeout is not a failing test, so these are not counted as caught.

### Re-run after the new tests

A filtered re-run (`-F` on the functions that had a miss, same settings) on the merged tests: 
- `src/networkpolicy.rs`: 17 mutants tested in 7m: 15 caught, 2 unviable
- `src/pathpolicy.rs`: 2 mutants tested in 2m: 1 caught, 1 unviable
- `src/commandpolicy.rs`: 12 mutants tested in 6m: 11 caught, 1 unviable
- `src/workspace.rs`: 6 mutants tested in 4m: 5 caught, 1 unviable

These re-runs cover only the functions filtered, not the whole file; the first-run counts above are the whole-file figure. Twenty-six files were run through `cargo mutants`; for `hook` no mutant was viable (see below) and `lib` has no mutants, so 24 had at least one mutant tested. The hand-picked rows above cover `journal`, `blobstore`, `argtext`, `changeset`, `writeback` and `records` by hand, not by `cargo mutants`.

## `model.rs`, and public names no test mentions (2026-12-19)

`src/model.rs` (10 mutants, `cargo mutants` 27.1.0, `-j 1`, own copy and target directory, through `build-slot`): 2 caught, 6 unviable, **2 missed**, both on `ModelError`:

- `src/model.rs:61:9`, `<impl Display for ModelError>::fmt` -> `Ok(Default::default())`
- `src/model.rs:67:9`, `<impl Error for ModelError>::source` -> `None`

Tests added (`tests/model_error.rs`): the display carries the provider's message; the source equals the provider error's own source, with a control that a JSON provider error has one, so `None` is told apart. Filtered re-run (`-F ModelError`) with these tests: run 2026-12-20 with `tests/model_error.rs` as merged in #70: 4 mutants, 2 caught (`Display::fmt` → `Ok(Default::default())` and `Error::source` → `None`, the two that were missed), 2 unviable (`From::from` → `Default::default()` and `source` → `Some(Box::leak(…))`, which do not compile); 0 missed.

Public names in `src/lib.rs` with no word match in `tests/` or `examples/` (word search over `git ls-files`; control: `Driver` matches, a made-up name does not): 16 of 128. `ApprovalStore`, `Change`, `EventSink`, `ExecResult`, `FileStamp`, `Ledger`, `LedgerLine`, `MessageToolCall`, `MessageToolResult`, `NetworkPolicy`, `NetworkPolicyError`, `Recorded`, `ResumeReport`, `SecretPolicy`, `SecretPolicyError`, `Stored`. `NetworkPolicy` and `SecretPolicy` (and their errors) have unit tests inside `src/`. Indirect use checked 2026-12-20 (by name, over `tests/` and `examples/`, at main bbd369a): reached through a function or field a test calls: `Change` (`needing_approval`, `tests/changeset.rs`), `EventSink` (`set_sink`, `tests/events.rs` and four more), `ExecResult` (`exec`, `tests/antspawn.rs`, `tests/antspawn_live.rs`), `MessageToolCall` and `MessageToolResult` (`tool_calls`/`tool_results`, `tests/context.rs`), `Ledger` and `LedgerLine` (`MemoryLedger`, `tests/writeback.rs` and three more), `Recorded` (`write_back_recorded`, `tests/writeback_recorded.rs`), `ResumeReport` (`check_resume`, `tests/writeback_recorded.rs`), `ApprovalStore` (`MemoryApprovals`, `tests/workspace.rs`), `Stored` (`.records` of `RecordLog::list`, `tests/records.rs`). No outside test reached `NetworkPolicy`, `NetworkPolicyError`, `SecretPolicy`, `SecretPolicyError` or `FileStamp`, so `tests/policies_public.rs` was written for them (5 tests: a hook refuses a listed host and a named secret and lets another call through; a file whose examples disagree or whose rule has no justification does not load; a stamp's size and hash differ with the bytes). A name found by this method is reached, not asserted on field by field.

## `hook`: not covered by `cargo mutants`, tested by hand

`cargo mutants` generated 5 mutants for `src/hook.rs` and all 5 were unviable: they replace a return value with `Default::default()`, and `ToolOutcome`, `ModelDecision`, `ToolDecision` and `Option<ToolOutcome>` do not all implement `Default` (so none of `ToolOutcome::ok`, `ToolOutcome::error`, the three default hook methods compiled as mutants). That is a hole, not a result: the module has **no `cargo mutants` evidence at all**.

What was done instead: direct tests of every public function with a behaviour (`tests/hooks.rs`: a hook that overrides nothing allows, continues and keeps the outcome; `ToolOutcome::ok` and `::error` carry their text and flag), and six hand-written mutants (the script and anchors as in the first table, `cargo test --test hooks`, jobs 1): `ok` marks an error; `error` does not; default `before_model` stops; default `before_tool` denies; default `after_tool` replaces the outcome; `ok` drops its text. All six caught.

**Not tested for `hook`:** `Hook::on_stop`'s default is an empty body, so no observable behaviour distinguishes it from removing the call; the driver's use of `on_stop` is covered by the other hook tests, not this default. The `StopReason` and `ToolCall` types have no behaviour to mutate.

## Not yet run

Everything under `src/` that has code has now been run through `cargo mutants` (26 files) except `lib` (no mutants). The first table above (16 hand-picked mutants) is kept as the record of an earlier method; `journal`, `blobstore`, `argtext`, `changeset`, `writeback` and `records` were then run whole with `cargo mutants`, so the `cargo mutants` section is the ledger. Not covered at all: the `ChildLines` pipe and the success path of `AntSpawnSandbox::open_session` (above), and `Hook::on_stop`'s default. The `cargo mutants` runs used `--all-features`; `src/` code behind other cfgs is not covered. Add rows rather than reading the tables as a verdict on a file.

## `antspawn`: `ChildLines` and `open_session` against a real `spawn` (antspawn lane's run, 2026-12-19)

Not run by this lane: the antspawn lane ran it at agent-loop b63b15b with the live test (then not `#[ignore]`d) and a real `spawn.exe`, and pm-ants relayed its output (ROADMAP W13 has the raw lines). Of the 7 mutants generated for `ChildLines` and `open_session`: caught 4 (the three `ChildLines::recv` mutants and `AntSpawnSandbox::open_session` -> `Ok(())`), unviable 1 (`ChildLines::start`), timeout 1 (`ChildLines::send` -> `Ok(())`: the session waits for a reply to a request that was never sent; the current test bounds the wait at 90 s, which has not been observed), **missed 1: `ChildLines::drop` -> `()`**. The drop mutant (it ends the child's input and reaps the child) stays a named survivor: nothing in the test can observe the child's process after the drop. The six earlier "untested" entries for these functions are superseded by this run, except `drop`.

### Second run, with the `#[ignore]`d live test (antspawn lane, 2026-12-20, agent-loop bbd369a)

Not run by this lane; the antspawn lane ran `cargo mutants --file src/antspawn.rs -F "ChildLines|open_session" -j 1 --all-features -- -- --ignored` once with `AGENT_LOOP_LIVE_SPAWN` set (the `--ignored` form selected and ran the live test), and pm-ants relayed the raw lines. Summary: `7 mutants tested in 7m: 1 missed, 4 caught, 1 unviable, 1 timeouts`, exit 3. Baseline: 131 s build, 12 s test. Caught 4: the three `ChildLines::recv` mutants (`Ok(None)`, `Ok(Some(String::new()))`, `Ok(Some("xyzzy".into()))`) and `open_session` -> `Ok(())`. Unviable 1: `ChildLines::start` -> `Ok(Default::default())`. Timeout 1: `ChildLines::send` -> `Ok(())` (antspawn.rs:459), cut at 63 s against the 12 s baseline; it was not caught as a failure at the test's 90 s bound, as had been predicted: the run ended it as a timeout first (63 s cut, against a 12 s baseline, so the hang is detected only because the unmutated test never runs that long). Whether cargo-mutants' limit was the reason it ended first is this lane's reading, not seen. Missed 1: `ChildLines::drop` -> `()` (antspawn.rs:480; its test took 42 s). Same shape as the first run.

`ChildLines::drop`: `tests/antspawn_child.rs` (Unix only) starts `ChildLines` on a stand-in `spawn` script that answers `opened`, reads until its input ends, sleeps one second and writes a marker file; after the drop returns the marker must exist. It compiles to nothing on Windows. Known-bad, run by this lane 2026-12-20 on Linux (WSL Ubuntu-24.04, a `git archive` of the branch at 3f7c5a1, one `cargo test --test antspawn_child` each): with the real `drop` the test passed (`1 passed; 0 failed`, 1.02 s); with the body of `ChildLines::drop` emptied by hand (the `drop` -> `()` mutant, applied by a script that asserted one match) it failed at the marker assertion (`drop returned before the child exited`, `0 passed; 1 failed`). That is the mutant killed on Linux by this test; it was applied by hand, not by cargo-mutants, and macOS has not been run locally.

## `driver.rs`: whole-file re-run (2026-12-20, ref 473dbb3)

`cargo mutants --file src/driver.rs -j 1 --all-features` through the slot, on the branch head 473dbb3 (the run was started there; it was not re-run on later commits, which touch docs, an example and tests only): **83 mutants, 62 caught, 20 unviable, 1 missed, 0 timeouts** (45 minutes, exit 2). The first run of this file (above) had 50 caught, 13 missed and 20 unviable; the unviable set is the same size.

Missed 1, by name: `src/driver.rs:273:54: replace || with && in Driver<M, T, S>::summarise_context`. The line is the check that the shaped history still ends with the turn's prompt: `Arc::ptr_eq(last, &prompt) || **last == *prompt`. The last element of `shaped` is taken from `all`, whose last element is `prompt` itself, so `ptr_eq` is true whenever the check is reached and `&&` agrees with `||`. Read from the code at 473dbb3: `all` ends with `prompt.clone()` (the same `Arc`), and `shaped` ends either with that element (`all[from..]` is not empty), where `ptr_eq` is true and `||` and `&&` agree, or, when `from` equals `all.len()`, with the summary message. In the second case `ptr_eq` is false and the two forms differ only if the turn's prompt is equal to the summary message's exact text (`Summary of the earlier turns of this conversation (they are no longer shown):` and the summary), which needs `tail` of 0 so that `from` can reach the end. So the mutant is distinguishable only for that configuration with that prompt; no test was written for it. This is this lane's reading of the code, not a proof. The same line in `shape_context` has its mutants caught.

## `writeback.rs` and `stagedwriteback.rs`: the audit-line gate, and `FsLedger` (2026-12-21, by hand, not a cargo-mutants run)

Two hand-made mutants on the branch `fail-closed-ledger`; a whole-file `cargo mutants` run on these two files has not been done.

- `Audit::gate` made to return `Ok` after a failed line: four tests fail in three binaries (`a_ledger_that_cannot_write_the_approved_line_stops_the_apply` and the tool test in `tests/writeback.rs`, `..._leaves_no_intent_and_no_change` in `tests/writeback_recorded.rs`, `..._means_apply_is_never_sent` in `tests/stagedwriteback.rs`); the same tests pass with the real gate, and the controls with a working ledger pass in both.
- `FsLedger::record` made to turn a write error into `Ok(())`, run on Linux (WSL, Ubuntu 24.04): `tests/fs_ledger.rs` `dev_full::a_ledger_file_that_cannot_be_written_stops_the_apply` fails, the other three pass; with the real code all four pass. That test is `cfg(target_os = "linux")` (it writes to `/dev/full`), so on Windows and macOS CI the test file runs three tests.

## `writeback.rs` and `stagedwriteback.rs`: whole-file `cargo mutants` run (2026-12-21, ref 94b92a9)

`cargo mutants --file src/writeback.rs --file src/stagedwriteback.rs -j 1 --all-features` (cargo-mutants 27.1.0) through the slot, on the branch `fail-closed-ledger` at 94b92a9 (clean tree). Baseline 136 s build + 23 s test, test timeout auto-set to 119 s.

**64 mutants tested in 37 min: 43 caught, 21 unviable, 0 missed, 0 timeouts; exit code 0.** The count agrees with `cargo mutants --list` for the two files (40 + 24). Unviable mutants do not compile and were not run. This run covers the audit-line gate, `Audit`, `FsLedger` and the existing write-back code in the two files; it is a run of one ref, not of later commits.
## `budget.rs`: `SpendPool` and `PooledCap` (2026-12-21, by hand, not a cargo-mutants run)

Six hand-made mutants on the branch `sub-agents`, each restored from a backup after its run (`cargo test --lib --test spend_pool`). A whole-file `cargo mutants` run on `src/budget.rs` has not been done for the new code.

| Mutant | Caught by |
|---|---|
| `PooledCap::check` asks the inner policy about the run's own spend, ignoring the pool | 5 of the 9 tests in `tests/spend_pool.rs` |
| `SpendPool::combined` adds the run's own spend to the pool (double counting) | 4 of the 9 in `tests/spend_pool.rs` |
| a poisoned pool makes `PooledCap` continue | `budget::tests::a_poisoned_pool_stops_the_run_and_does_not_read_as_zero` |
| a poisoned pool is read as an empty pool | the same unit test |
| a new file `src/moved.rs` holding a `Mutex<crate::Spent>` and an `.await` (the lock moved out of `budget.rs`, path-qualified) | the same test (the scan reads every file in `src/` with `Mutex` and `Spent` in its code; a first version that matched the text `Mutex<Spent>` would have missed this one) |
| an `async fn` with an `.await` in `src/budget.rs` | `the_file_that_holds_the_pools_lock_has_no_await_so_it_is_never_held_across_one` |

With the real code all 9 integration tests and both unit tests pass. The source scan in the last row is a blunt check; `#![deny(clippy::await_holding_lock)]` at the top of the module is the guard.

## `subagent.rs`: `SubAgentTool` (2026-12-21, by hand, not a cargo-mutants run)

Six hand-made single-site mutants on the branch `sub-agents`, each restored from a backup after its run (`cargo test --test subagent`, 7 tests; all 7 pass with the real code). A whole-file `cargo mutants` run on `src/subagent.rs` has not been done.

| Mutant | Failing tests |
|---|---|
| the child's session id is the call id alone (no parent prefix) | `the_childs_answer_is_the_tool_outcome_and_its_session_is_parent_slash_call_id` |
| the child's spend is added to the pool twice | 4 tests (the pool-once, cap, resume and parent-cap tests) |
| a stopped child's spend is not added | `a_child_at_its_own_cap_...` and `a_repeated_call_over_the_same_session_resumes_the_saved_child` |
| a stopped child returns an ok outcome | `a_child_whose_provider_reports_no_usage_...`, `a_child_at_its_own_cap_...`, the resume test |
| the model's `token_cap` argument sets the cap | `a_child_at_its_own_cap_...` (it sends `token_cap`, `max_turns` and `model` the tool must not read) |
| the role is ignored (always `"r"`) | `an_unknown_role_a_wrong_tool_and_missing_arguments_are_errors_and_no_child_runs` |

The first mutant did not apply on its first run (Git Bash rewrote the `/{id}` anchor into a path and the script's own assertion stopped it); it was re-run with `MSYS_NO_PATHCONV=1`, and the diff showed one changed line before the test ran.

## `subagent.rs` and `budget.rs`: a child's cap is what the parent has left (2026-12-21, by hand, not a cargo-mutants run)

Eight hand-made single-site mutants on the branch `sub-agents` (`cargo test --test subagent --test spend_pool --lib`; with the real code: 17 unit, 12 `spend_pool` and 11 `subagent` tests pass, 0 fail), each restored from a backup after its run. The mutated file's diff size is printed before each run (every one changed 1 to 2 lines).

| Mutant | Failing tests |
|---|---|
| a child's cap ignores what the parent has left (the recipe's cap only) | `a_childs_cap_shrinks_to_what_the_parent_has_left`, `the_parents_total_stays_within_its_cap_plus_one_parent_call_plus_one_child_call` |
| `max` instead of `min` of the recipe's cap and what is left | `a_childs_cap_shrinks_...`, `a_recipe_cap_below_what_the_parent_has_left_still_applies` |
| a parent with nothing left is not declined | `a_parent_with_nothing_left_declines_the_child_without_starting_it` |
| `remaining` wraps below zero | `a_pool_that_knows_the_cap_says_what_is_left_and_never_goes_below_zero` and the decline test |
| `remaining` leaves out what the pool holds | `a_pool_that_knows_the_cap_...` |
| `PooledCap` does not publish the run's own spend | `a_pool_that_knows_the_cap_...`, the decline test, `a_childs_cap_shrinks_...` |
| an `async fn` with an `.await` in `src/budget.rs` | `the_file_that_holds_the_pools_lock_has_no_await_so_it_is_never_held_across_one` |
| the pool's lock moved to `src/moved.rs` as `Mutex<crate::Spent>` with an `.await` | the same test |

The await scan first matched any file with `Mutex` and `Spent` in its code, which also matched `src/subagent.rs` (its own mutex, and `async fn call`), so it failed on the real code; it now looks for a line that puts `Mutex<` around `Spent` or `PoolState`.

## `subagent.rs`: declined write-backs (`CountingLedger`, `DeclineCounter`) (2026-12-21, by hand, not a cargo-mutants run)

Six hand-made single-site mutants on the branch `sub-agents` (`cargo test --test subagent_decline --test subagent --test spend_pool --lib`; real code: 17 unit, 12 `spend_pool`, 11 `subagent` and 5 `subagent_decline` tests pass, 0 fail), each restored from a backup; the diff size printed before each run was one changed line.

| Mutant | Failing tests |
|---|---|
| declines are never counted | 4 of the 5 `subagent_decline` tests |
| a count at or above the earlier one is a decline (`>=` for `>`) | 4 `subagent` tests and 3 `subagent_decline` tests |
| an earlier child's declines count (`> 0` for `> declined_before`) | `only_this_childs_declines_count_not_an_earlier_childs` |
| an `approved` line counts as a decline | the ledger test, `an_approved_write_back_is_an_ordinary_answer_...`, the earlier-child test |
| `policy-deny` is not counted | `the_counting_ledger_counts_a_person_saying_no_and_a_policy_refusing_and_forwards_every_line` |
| the counting ledger does not forward the line | the ledger test and the declined-write-back test |

Two things went wrong on the way and were corrected: a test that sent a policy-refused write-back through a driver failed on the real code (the tool is hidden from the model under that policy, so the driver rejects the call), and was replaced by the direct ledger test; and two mutants did not apply on the first run because `cargo fmt` had split their anchor over lines, so their first results were empty and were re-run.

## `subagent.rs`: depth limit (2026-12-23, by hand, not a cargo-mutants run)

Two hand-made single-site mutants on the branch `sub-agents` (`cargo test --all-features --test subagent_depth`; real code: 5 tests pass), each restored from a backup; the diff size printed before each run was the same 24 inserted lines as the unmutated branch (the mutant replaces one expression in place).

| Mutant | Result |
|---|---|
| `>` for `>=` in the depth check | 4 of the 5 tests fail; the top-level test passes |
| the check disabled (`false &&`) | the same 4 fail; the top-level test passes |

## `LedgerLine::agent` and `AgentLedger` (2026-12-23, by hand, not a cargo-mutants run)

Four hand-made single-line mutants on the branch `sub-agents` (`cargo test --all-features --test ledger_agent`; real code: 6 tests pass; the whole suite at the same tree: 39 test binaries, 39 result lines, 0 failed, exit 0), each restored from a backup; the diff size printed before each was 1 insertion and 1 deletion.

| Mutant | Result |
|---|---|
| the ledger always overwrites the agent (`if true`) | `a_line_that_already_names_an_agent_keeps_it` fails |
| the ledger never stamps | 2 fail: the stamping test and the two-agents test |
| a `None` agent is written as `"agent":null` (`skip_serializing_if` removed) | `a_line_with_no_agent_serialises_without_the_key_...` fails |
| `#[serde(default)]` removed from the field | **0 fail, 6 pass** |

The last one is not a test gap in my reading, not a proof: serde's derive reads a missing `Option` field as `None` without `#[serde(default)]`, so removing it changes nothing a line can show; the test of an old line without the key passes under it and under the real code.

## `Event::Child` and `Recipe::events` (2026-12-23, by hand, not a cargo-mutants run)

Four hand-made mutants on the branch `sub-agents` (`cargo test --all-features --test subagent_events`; real code: 5 tests pass), each restored from a backup.

| Mutant | Failing tests |
|---|---|
| every child event is wrapped with the agent `parent` instead of the child's session id | `a_childs_events_reach_the_sink_wrapped_with_its_session_id`, `a_second_child_is_told_apart_by_its_session_id` |
| the recipe's sink is never installed | those two and `a_childs_events_sit_between_the_parents_tool_started_and_tool_finished` |
| a `Status` folds a `Child` event's inner event | `a_childs_events_do_not_change_the_parents_status` |
| events pass to the sink without the `Child` wrapper | the same three as the sink-never-installed mutant |

In all four the no-sink control test passes, so the failures come from the mutated line, not from a test that fails on its own.

## `src/subagent.rs` and `src/budget.rs`, whole files (2026-12-23, cargo-mutants 27.1.0)

Tree at `0d13591`, `cargo mutants --file src/subagent.rs --file src/budget.rs -j 1 --all-features`: 53 mutants listed (53 lines of `--list`), **42 caught, 1 missed, 10 unviable, 0 timeouts**, exit code 2 (a mutant was missed), 38 minutes.

| File | Caught | Missed | Unviable |
|---|---|---|---|
| `src/subagent.rs` | 15 | 1 | 6 |
| `src/budget.rs` | 27 | 0 | 4 |

The one miss was `src/subagent.rs:233:12: delete ! in <impl ToolHost for SubAgentTool<M,T,S,F>>::definitions`, the roles text of the tool description. `the_roles_text_is_added_to_the_tools_description_and_only_when_given` in `tests/subagent.rs` closes it: with the real code `--test subagent` passes 12 of 12; with the hand-applied mutant (`if !self.roles.is_empty()` to `if self.roles.is_empty()`, 1 insertion and 1 deletion, restored afterwards) it passes 11 and fails that one test. That second result is a hand-made rerun of the one mutant, not a new whole-file run.

## `HookChain` in `src/hook.rs` (2026-12-26, hand-made mutants at `6e62b3f`)

Six one-line mutants, each applied to a backup-restored `src/hook.rs` (anchor count 1, `git diff --numstat` printed, restore diff empty), run with `cargo test --locked --all-features --test hookchain`. Control: the unmutated tree passes all 10 tests (suite at `6e62b3f`: 311 passed, 0 failed). These are hand-picked, not a cargo-mutants run, so they show the chain's rules are pinned, not that no mutant survives.

| Mutant | Tests that failed |
|---|---|
| `before_model` ignores a `Stop` (`return stop;` becomes `let _ = stop;`) | `the_first_model_stop_wins_and_later_hooks_are_not_asked` |
| `before_tool` ignores a `Deny` | `a_deny_after_an_allow_still_wins`, `a_deny_after_a_patch_denies`, `the_first_deny_wins_and_later_hooks_are_not_asked` |
| a patch is not what the next hook sees | `a_patch_is_what_the_next_hook_sees_and_the_last_patch_is_returned` |
| the last patch is dropped (`Some(_) => Allow`) | `a_patch_is_what_the_next_hook_sees_and_the_last_patch_is_returned` |
| a rewrite is not what the next hook sees | `a_rewrite_is_what_the_next_hook_sees_and_the_last_rewrite_is_returned` |
| `on_stop` tells only the first hook (`break`) | `every_hook_is_told_of_a_stop_in_order` |

## `a_call_whose_answer_was_saved_is_not_run_again_on_resume` (2026-12-26, hand-made, `src/driver.rs`)

Run with `cargo test --locked --all-features --test journal`; anchor count 1, restore diff empty after each. Control: the unmutated tree passes all 5 tests in the file.

| Mutant | Result |
|---|---|
| remove the `self.snapshot(run)?` that follows `run.answer(..)` | **survived** (5 passed): the next model call's save also holds the answer, so the crash on save 4 still finds it saved. An equivalent mutant for this test, not a catch. |
| move that `self.snapshot(run)?` to before `run.answer(..)` | the named test FAILED (the saved run lacks the answer, so the second life ran the tool again); the other 4 passed |

## `ToolHost::call_shared` in `src/driver.rs` (2026-12-26, hand-made mutants at `ee5e881`)

Run with `cargo test --locked --all-features --test concurrent_calls`; each anchor count 1, `git diff --numstat` 1 line, restore diff empty. Control: the unmutated tree passes all 4 tests. Hand-picked, not a cargo-mutants run.

| Mutant | Tests that failed |
|---|---|
| the shared futures are awaited one after another instead of joined | `two_calls_in_one_step_overlap`, `answers_and_events_are_in_call_order_whichever_finishes_first` (both hit the 5 s timeout) |
| the outcomes are paired with the calls in reverse | `answers_and_events_are_in_call_order_whichever_finishes_first` |
| a denied call is also started | `a_hook_deny_on_one_call_does_not_stop_the_other` |
| the probe says the host does not share | `two_calls_in_one_step_overlap`, `a_hook_deny_on_one_call_does_not_stop_the_other`, `answers_and_events_are_in_call_order_whichever_finishes_first` |

Not covered by a test: the fall-back when the host returns a shared future for the first call and `None` for a later one (the allowed calls then run one at a time through `call`).

## `SpendPool::reserve` and `Slice` in `src/budget.rs` and `src/subagent.rs` (2026-12-26, hand-made mutants at `2e8a3f9`)

Run with `cargo test --locked --all-features --test spend_slices`; each anchor count 1, 1-line diff, restore diff empty. Control: the unmutated tree passes all 8 tests. Hand-picked, not a cargo-mutants run.

| Mutant | Tests that failed |
|---|---|
| a slice is never held (`reserved` is not raised) | `a_sibling_sees_only_what_is_left_of_the_first_slice`, `settle_adds_what_was_spent_and_returns_the_unused_part_in_one_step`, `two_children_together_spend_at_most_the_parent_remainder_and_one_call` |
| `settle` does not release the slice | `settle_adds_what_was_spent_and_returns_the_unused_part_in_one_step`, `children_one_after_the_other_see_the_same_remainder_as_before_slices` |
| a dropped slice charges nothing | `a_slice_dropped_without_settle_is_charged_whole`, `a_slice_is_the_smaller_of_the_recipe_cap_and_what_is_left` |
| the child's cap ignores its slice (`cap = token_cap`) | `two_children_in_order_stay_within_the_remainder_and_one_call` only: the concurrent test still passes, because the second child is refused by the reservation alone |
| a slice that holds nothing is charged zero on drop (a bug this branch had and the pool test caught) | `a_pool_with_no_cap_holds_nothing_and_limits_nothing` |

## `SubAgentTool::call_shared` in `src/subagent.rs` (2026-12-26, hand-made mutants on `sub-shared`)

Run with `cargo test --locked --all-features --test subagent_shared`; each anchor count 1; the unmutated control (a no-op replacement) passes all 7 tests. Hand-picked, not a cargo-mutants run.

| Mutant | Tests that failed |
|---|---|
| `call_shared` never returns `Some` | `two_sub_agent_calls_in_one_step_are_in_flight_together`, `only_agent_run_is_shared_any_other_name_is_left_to_call`, `a_child_with_no_cap_of_its_own_takes_the_whole_remainder_and_its_sibling_is_declined` |
| `call_shared` returns `Some` for any tool name | `only_agent_run_is_shared_any_other_name_is_left_to_call` only |
| the child's cap ignores its slice (`cap = token_cap`) | first run: **survived** (every recipe cap equalled its slice). After adding `the_second_child_is_cut_to_what_the_first_left_even_when_its_recipe_allows_more` (recipe caps 80 against a remainder of 100): fails that test only |

## Repeat-apply refusal in `src/writeback.rs` and `src/stagedwriteback.rs` (2026-12-27, hand-made mutants on `repeat-apply`)

Run with `cargo test --locked --all-features --test writeback_repeat --test stagedwriteback_repeat`; each anchor count 1, tree committed first, restore diff empty after every run. Hand-picked, not a cargo-mutants run.

| Mutant | Tests that failed |
|---|---|
| control (anchor replaced by itself) | none: 9 of 9 pass |
| the applied check is `if false` | `a_set_already_applied_is_refused_and_apply_is_not_sent_again` |
| the unfinished-intent check is off | `a_set_with_an_unfinished_intent_is_refused_and_apply_is_not_sent` |
| the damage check is `if false` | `damaged_records_refuse_and_apply_is_not_sent` |
| unreadable records read as empty | `records_that_cannot_be_read_refuse` |
| any applied set refuses (hash not compared) | `a_different_set_under_the_same_session_still_applies` |
| the staged call to `repeat_refusal` replaced by `None` | all 3 staged tests |

The plain-path applied, unfinished and damage mutants were failed by the staged tests in the same run; the plain tests for those three were not shown failing by themselves here.
