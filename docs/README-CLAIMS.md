# README claims and the tests behind them (outside the Sub-agents paragraph)

Checked 2026-12-24 against the tree of branch `s2-follow-ups`. For the Sub-agents paragraph see the table in `docs/SUBAGENTS.md`. A test named here is the one that fails if the sentence stops being true; it is not a proof of the whole sentence. A claim with no test says so. **Assertions not read** beyond the five sampled below: a name here was checked to exist under `tests/`, nothing more.

| README claim | Test |
|---|---|
| `open`'s `max_turns` is the run's turn limit | `tests/maxturns.rs::the_open_argument_is_the_limit` |
| a cap stops a run at a boundary, saved and resumable, and the host carries the total into a new driver | `tests/budget.rs::a_token_cap_stops_the_run_at_a_boundary_and_it_resumes_with_the_carried_total` |
| a cap counts input plus output, or a reported total | `tests/budget.rs::input_and_output_only_hit_the_cap`, `a_provider_that_reports_only_a_total_hits_the_cap`, `with_all_three_input_plus_output_wins_even_when_the_total_disagrees`, `one_counter_and_a_larger_total_counts_the_total` |
| a capped run stops after the first response that reports no usage (`StopReason::UsageUnreported`) | `tests/budget.rs::a_capped_run_stops_after_the_first_response_that_reports_no_usage` |
| `allow_unreported_usage` keeps it running | `tests/budget.rs::the_named_opt_out_keeps_a_capped_run_going_without_usage` |
| a driver stops and resumes from a saved session | `tests/blob_store.rs::a_driver_stops_and_resumes_from_a_blob_store`, `tests/mock_loop.rs::resume_after_crash_matches_uninterrupted_run` |
| a damaged claim fails closed until `BlobStore::clear_torn` | `tests/blob_store.rs::a_damaged_newest_snapshot_falls_back_and_a_damaged_claim_fails_closed_until_cleared`, `a_snapshot_damaged_on_disk_falls_back_and_can_be_cleared` |
| a damaged inbox message is skipped and listed | `tests/blob_inbox.rs::a_damaged_message_is_skipped_and_listed_and_its_id_is_not_reused` |
| `save_journal`/`load_journal` keep one hash-checked blob per sequence number | `tests/blob_store.rs::the_journal_is_kept_per_sequence_the_newest_two_survive_and_a_damaged_one_is_skipped` |
| a damaged record is reported torn, never trusted | `tests/records.rs::a_torn_value_is_reported_and_never_trusted`, `a_value_damaged_on_disk_is_reported_torn` |
| a lost final record cannot be detected | `tests/records.rs::a_missing_record_in_the_middle_is_a_gap_and_a_lost_last_one_is_not_detectable` |
| only a backend meeting `durable_records_needs()` gives records the durable guarantee; one that does not declare it fails | `tests/records.rs::only_fs_durable_meets_the_durable_needs_and_round_trips`, `a_store_that_does_not_declare_the_needs_fails_instead_of_losing_records` |
| `RecordedWriteBackTool` is offered exactly when the plain tool is, records declines, and tells the model when a record cannot be written | `tests/recorded_tool.rs::it_is_offered_exactly_when_the_plain_tool_is`, `a_declined_call_is_an_error_result_and_is_recorded`, `if_the_intent_cannot_be_recorded_the_model_is_told_and_nothing_is_written` |
| a run that finishes on the call that crosses the cap is not stopped | `tests/readme_claims.rs::a_run_that_finishes_on_the_call_that_crosses_the_cap_is_not_stopped` |
| `open`'s prompt and turn limit are used only when nothing is saved | `tests/readme_claims.rs::open_takes_its_prompt_and_turn_limit_only_when_nothing_is_saved` |
| `cargo run --example quickstart` runs | `tests/readme_claims.rs::the_quickstart_example_runs_and_prints_its_scripted_answer` |
| `FileStore` and `FileInbox` are removed | the two `compile_fail,E0432` doctests in `src/lib.rs` |
| `ModelStream::from_rig` is how this crate builds a `ModelStream`; one cannot be built from a stream that is not rig's | the `compile_fail,E0603` doctest in `src/lib.rs` (the field is private) |
| `WriteBackTool` takes no record log | `tests/readme_claims.rs::a_write_back_tool_has_these_fields_and_no_record_log` (a compile-time pin on its field list) |
| `HookChain` asks hooks in order; the first deny or stop wins | `tests/hookchain.rs` (10 tests; 6 hand mutants in `docs/MUTATION.md`) |
| `PathPolicy::from_toml` and `CommandPolicy::from_toml` build hooks | `tests/pathpolicy.rs`, `tests/commandpolicy.rs` |
| a `Journal` around the tools returns the recorded outcome for a re-issued call; without it the call runs again | `tests/journal.rs::without_the_journal_the_charge_repeats`, `::journal_stops_the_repeat_across_a_restart` |
| a call whose answer was saved is not run again on resume | `tests/journal.rs::a_call_whose_answer_was_saved_is_not_run_again_on_resume` (hand-broken: one break fails it, one equivalent break survives; `docs/MUTATION.md`) |
| `EventLog::events()` is a `Vec<Event>`; `Event` is `Debug` and `Clone` | `tests/readme_claims.rs::an_event_log_returns_a_vec_of_debug_clone_events` (a compile pin) |
| `with_max_depth(n)` and `.at_depth(d)` refuse a call at `depth >= max_depth`; default `max_depth` 1 | `tests/subagent_depth.rs` |
| `examples/writeback.rs` and the `Approver` signature | `cargo clippy --all-targets --examples` builds the example; the `Approver` impl in it is the signature |

## Sampled by hand (2026-12-24, tree `s2-follow-ups`)

Each named test was run against a one-line hand-made mutant of the code it covers: anchor found exactly once, diff 1 line changed, the test FAILED, and the file was restored (diff empty afterwards). The first five are existing tests; the rest are the new ones. The new ones ran green on the real tree in the full suite at the final head (see the PR).

| Test | Mutant | Result |
|---|---|---|
| `maxturns::the_open_argument_is_the_limit` | `open` adds 1 to `max_turns` | FAILED |
| `budget::a_capped_run_stops_after_the_first_response_that_reports_no_usage` | the unreported-usage stop is switched off | FAILED |
| `records::a_torn_value_is_reported_and_never_trusted` | a torn value is dropped from `torn` | FAILED |
| `recorded_tool::it_is_offered_exactly_when_the_plain_tool_is` | the offer test compares against `Ask` instead of `Deny` | FAILED |
| `blob_store::a_damaged_newest_snapshot_falls_back_and_a_damaged_claim_fails_closed_until_cleared` | `clear_torn` picks the newest unverified file | FAILED |
| `readme_claims::open_takes_its_prompt_and_turn_limit_only_when_nothing_is_saved` | `open` applies `max_turns` to a saved run | FAILED (a first version of this test let that mutant through; it now resumes for two more calls) |
| `readme_claims::a_run_that_finishes_on_the_call_that_crosses_the_cap_is_not_stopped` | the run checks the cap when it is `Done` | FAILED |
| the two `compile_fail` doctests | `pub struct FileStore;` and `pub struct FileInbox;` added to the crate | both FAILED |
| `readme_claims::the_quickstart_example_runs_and_prints_its_scripted_answer` | `examples/quickstart.rs` calls `ToolOutcome::okk` (does not exist) | FAILED: `E0599` while compiling the example |
| `readme_claims::a_write_back_tool_has_these_fields_and_no_record_log` | `WriteBackTool` gains a field `records` | FAILED: `E0027`, the test's pattern does not mention it |
| the `compile_fail,E0603` doctest on `ModelStream` | the field is made `pub` | FAILED |

## Claims stated, not tested

- Saved sessions are engine-specific: stated, not tested (a design statement; the README says so).
- Power-cut survival on ext4 and NTFS, and macOS being unverified: stated, not tested here; the evidence is PersistAnt's own runs.

Counted (2026-12-24): 21 claims; 19 with a named test; 2 stated, not tested. The 5 existing tests and all 6 new pins above were each shown failing against a hand-made break; the other 8 named tests in the table were not sampled (assertions not read).

Added 2026-12-26 after reader round 1 of `README.md` at `b4379bb` (CLEAR=2 HINTED=3 MISSING=2): 6 claims (the rows after the `WriteBackTool` row), each with a named test or build; the new compile pin is not yet hand-broken. Rounds 2 and 3 (CLEAR=3 HINTED=3 MISSING=1; CLEAR=4 HINTED=3 MISSING=0) found the missing Journal wiring (a `Journal` is a `ToolHost` passed to `Driver::new`), which the README now states with its two existing tests. The README now says a call whose answer was saved is not run again on resume, with its own test. The three HINTED tasks left after round 3 are the scripted-model code and the write-back field types (both are in `examples/quickstart.rs` and `examples/writeback.rs`, which a README-only reader may not open) and how to build a `BlobStore`; the README points to the examples and does not copy them.

Reader trial record (2026-12-26, Sonnet, README only, seven tasks each round; counts are CLEAR/HINTED/MISSING): round 1 at `b4379bb` 2/3/2; round 2 at `14c4c5e` 3/3/1; round 3 at `ff5875a` 4/3/0. Labels: (1) in round 3 the reader wrote "Task 6 was partly MISSING (Journal wiring), but I scored it HINTED because the resume mechanism itself is stated. Counting that part as MISSING would give CLEAR=4 HINTED=2 MISSING=1"; the table above uses the reader's own scored count, 4/3/0. (2) Commit `4dde83e` (the Journal paragraph, written after round 3) was not re-read by a reader; round 3 read `ff5875a`. The README names `examples/quickstart.rs` and `examples/writeback.rs` for the three tasks left HINTED.

## The repeat-apply surface (2026-12-27, branch `claims-3b` on `repeat-apply` 39785b9)

Each sentence about a recorded write-back refusing a repeat, from `README.md`, the crate rustdoc (`src/writeback.rs`, `src/stagedwriteback.rs`) and `docs/SUBAGENTS.md` 3b, with the test that fails if it stops being true. Gaps are named by kind. "Hand-break" is a hand-made mutant that turns the named test red (`docs/MUTATION.md`, repeat-apply section); "red first" is a test written before the code that made it pass.

| Sentence | Test | Gap kind / evidence |
|---|---|---|
| README: a recorded write-back refuses a set whose records show it applied | `tests/writeback_repeat.rs::a_set_recorded_as_applied_is_refused_the_second_time_and_the_real_tree_is_untouched`, `tests/stagedwriteback_repeat.rs::a_set_already_applied_is_refused_and_apply_is_not_sent_again` | none; hand-break: applied check off, red by name (staged test; plain test not shown red by itself) |
| README: ... or an earlier write-back of it that never finished | `a_set_with_an_intent_that_never_finished_is_refused_and_stays_unfinished`, `a_set_with_an_unfinished_intent_is_refused_and_apply_is_not_sent`, and after the fix `an_unfinished_intent_is_still_remembered_after_another_set_was_written_and_finished` (both paths) | **found by this census:** the first version read one `ResumeFacts::unfinished` slot, which a later intent for a different set replaces; the check now scans every intent. Red first on both paths (the person was asked), green after the fix. Hand-break of the fix: not run yet |
| README: ... and refuses over records that are damaged or cannot be read | `a_damaged_record_refuses`, `records_that_cannot_be_read_refuse`, `damaged_records_refuse_and_apply_is_not_sent` | none for the plain path; staged covers damage only (no unreadable test): **gap kind: path not covered** |
| README: the real tree is not touched | the plain tests assert the tree equals the base after the refusal; the staged tests assert `apply` was sent 0 times | none |
| README: `write_back_staged_recorded` too | the three staged tests | none |
| rustdoc of `repeat_refusal`: `None` when the records are readable, intact and hold neither an applied nor an unfinished write-back of this set | `a_different_set_under_the_same_session_still_applies`, `a_set_the_person_denied_can_be_proposed_again` | none; hand-break: any applied set refuses, red by name |
| `docs/SUBAGENTS.md` 3b: refusing writes no `done`, which would settle the unfinished intent | `a_set_with_an_intent_that_never_finished_is_refused_and_stays_unfinished` (plain only) | **gap kind: unasserted for the applied, damaged and unreadable refusals and for the staged path**; the README sentence does not claim it |
| `docs/SUBAGENTS.md` 3b / ledger: the refusal is audited as `writeback.refused` with `repeat-applied`, `repeat-unfinished`, `records-damaged` or `records-unreadable` | none | **gap kind: stated in code, not tested**; the words are not in the README |
| outcome of an `applied-recovered` done counts as applied | none | **gap kind: untested edge** (`starts_with("applied")`); no test records an `applied-recovered` done and then repeats the set |

Gap tests added the same day (green on arrival, because the code already did it; **not yet hand-broken**): the staged path with unreadable records (`records_that_cannot_be_read_refuse_and_apply_is_not_sent`); a refusal writes no record and is audited by name for an applied set, an unfinished set, damaged records and unreadable records, on both paths (`a_refusal_over_an_applied_set_is_audited_by_name_and_writes_no_record`, `a_refusal_over_an_unfinished_set_is_audited_by_name_and_writes_no_record`, `refusals_over_damaged_and_unreadable_records_are_audited_by_name`, `staged_refusals_are_audited_by_name_and_write_no_record`); an `applied-recovered` done counts as applied (`a_set_recorded_as_recovered_to_applied_counts_as_applied`). Run: `writeback_repeat` 11 passed, `stagedwriteback_repeat` 6 passed, 0 failed.
