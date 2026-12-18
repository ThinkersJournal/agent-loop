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

These re-runs cover only the functions filtered, not the whole file; the first-run counts above are the whole-file figure. Eighteen files were run through `cargo mutants`; for `hook` no mutant was viable, so 17 had at least one mutant tested, and `lib` has no mutants to run. The hand-picked rows above cover `journal`, `blobstore`, `argtext`, `changeset`, `writeback` and `records` by hand, not by `cargo mutants`.

## Not yet run

By `cargo mutants`: every `src/` file has now been run except `antspawn`, `budget`, `journal`, `blobstore`, `argtext`, `changeset`, `writeback` and `records`, which have the hand-picked rows above (and `antspawn`/`budget` the mutants named in the changelog) but not a whole-file `cargo mutants` run. That is the next work. Add rows rather than reading the tables as a verdict on a file.
