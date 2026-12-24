# README claims and the tests behind them (outside the Sub-agents paragraph)

Checked 2026-12-24 against the tree of branch `s2-follow-ups`. For the Sub-agents paragraph see the table in `docs/SUBAGENTS.md`. A test named here is the one that fails if the sentence stops being true; it is not a proof of the whole sentence. A claim with no test says so.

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

## Claims with no test found

Found by reading the test names under `tests/` and searching them for the claim's words (2026-12-24); a test that covers one under another name would move it to the table above.

- A run that finishes on the call that crosses the cap is not stopped: no test names this case (`tests/budget.rs::the_cap_boundary_is_cap_minus_one_continues_cap_and_above_stop` covers the boundary value, not a run that ends on that call).
- On `open`, `prompt` and `max_turns` are used only when nothing is saved: no test.
- A model that is not rig's cannot yet build a `ModelStream`: a statement about the type's constructors, no test.
- Saved sessions are engine-specific: a design statement, no test (the README says so).
- `WriteBackTool` does not keep records: no test.
- `FileStore` and `FileInbox` are removed: no test; a build that names them fails.
- Power-cut survival on ext4 and NTFS, and macOS being unverified: evidence from PersistAnt's own runs, not from a test here.
- `cargo run --example quickstart` runs: the example is built by CI (`clippy --all-targets --examples`); nothing runs it.

Counted: 13 claims with a named test, 8 with none found.
