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

## Not yet run

No mutant has been run on these `src/` files (a file with a row above is not complete either; add rows rather than reading the table as a verdict): `blobinbox`, `commandpolicy`, `context`, `control`, `events`, `hook`, `inbox`, `message`, `names`, `networkpolicy`, `pathpolicy`, `run`, `secretpolicy`, `stagedwriteback`, `store`, `tooldef`, `workspace`, and the rest of `driver`. Largest risk first when continuing: `stagedwriteback`, `networkpolicy`, `pathpolicy`, `commandpolicy`, `secretpolicy`, `blobinbox`, `workspace`.
