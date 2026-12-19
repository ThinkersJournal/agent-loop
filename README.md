# agent-loop

An agent loop core in Rust. Early and not published (`publish = false`, version 0.x).

It drives rig-agent's serialisable, sans-I/O run state machine behind our own seams: a `Driver` over a `Model`, a `ToolHost`
and a `SessionStore`, with a durable `Inbox`, typed `Event`s, `Hook`s, a `ContextPolicy`, an idempotency `Journal`, and the
workspace modes and change-set write-back that `docs/SANDBOX.md` describes. The run handle (`Run`) and its settings
(`RunConfig`) are our own types.

**Try it:** `cargo run --example quickstart` drives a `Driver` over a scripted model and one tool, with a token cap (`examples/quickstart.rs`; the model is rig-core's test mock, so nothing leaves the machine). To run it from your own crate, add `rig-core` and `rig-agent` (both with the `test-utils` feature), `serde_json` and `tokio` (`macros`, `rt`) next to `agent-loop`. Match rig's version to ours (`rig-core` and `rig-agent` 0.47). The wiring order, as the example does it: implement `Model` (`capabilities`, async `stream`) and `ToolHost` (`definitions` built with `ToolDef::new(name, description, json_schema)`, async `call`); `Driver::new(session, model, tools, store, RunConfig)`; optionally `set_sink(EventLog)` and `set_budget(TokenCap::new(n), Spent::default())` (the second argument is the spend carried over from an earlier run); `let mut run = driver.open(prompt, max_turns)?`; the `max_turns` there is the run's turn limit (`tests/maxturns.rs`); `driver.drive(&mut run).await` returns `End::Done(text)` or `End::Stopped` (a soft stop; the run is saved). To resume, build a `Driver` with the same session id and store and call `open` again: it loads the saved run, and its `prompt` and `max_turns` arguments are used only when nothing is saved (read from `Driver::open`). The driver streams, so a rig mock must be built with `MockCompletionModel::from_stream_turns`. rig's `Usage` is `#[non_exhaustive]`: build it with `Usage::default()` and assign its fields. A cap is checked only at the next model-call boundary, so a run that finishes on the call that crosses the cap is not stopped. A `Model` of your own wraps a rig provider: `ModelStream::from_rig(provider.stream(request.into_rig())?)`. A model that is not rig's cannot yet build a `ModelStream`. **A budget cap counts what the provider reports:** input and output, or a total when they are absent (see **Budget cap** below).

**Saved sessions are engine-specific.** What a `SessionStore` holds is rig-agent's serialised run, in its own format version, so
a session saved by this driver is designed to be resumed by this driver only, not by a driver built on another engine (a design statement; no test tries another engine). A fallback to goose-agent would cover new
sessions only. The traits `Model` and `ContextPolicy` still name rig-core types; `docs/WRAP.md` says what wrapping
them would cost and why that waits for a consumer.

**Workspace records** (`docs/RUN-RECORD.md`): the log and its resume fold exist (`RecordLog`, `ResumeFacts`; PersistAnt storage behind the
`persistant` feature), and `write_back_recorded` / `recover_unfinished` write and settle them, `check_resume` reads them at resume, and `RecordedWriteBackTool` is the write-back tool that keeps them (`WriteBackTool` does not). The guarantee is *detect, not survive*: a
record is stored through PersistAnt with a hash, so a record damaged by a crash or power cut is reported as torn, never trusted, but
over PersistAnt `fs` a record is not promised to survive a power cut. On **Unix and Windows**, a host that opens a backend meeting
`durable_records_needs()` (PersistAnt 0.29.6's `fs-durable`) and passes it to `RegistryBlobs` gets records, snapshots and messages that
survive a power cut at the scope PersistAnt tested: ext4 in a Hyper-V guest, and NTFS (3 of 3 cuts held in 2 runs, with a working control: unflushed data was lost 300 of 300). Not shown: the flush's own effect on NTFS; host power loss, the disk's cache and ReFS are not covered; macOS is unverified. A lost final record cannot be detected.

**Budget cap:** `Driver::set_budget` with a `TokenCap` stops a run (saved, resumable) at a model-call boundary once input plus output, or a reported total, reaches the cap; a capped run also stops after the first response that reports no usage at all (`StopReason::UsageUnreported`), unless the host calls `Driver::allow_unreported_usage`, which keeps it running but means that provider's spend is never counted.

**Sessions and inbox through PersistAnt:** `BlobStore` (a `SessionStore`) and `BlobInbox` (an `Inbox`) work over any `KeyedBlobs`
(PersistAnt `fs` with the `persistant` feature). Values are hash-checked; a damaged snapshot fails closed until `BlobStore::clear_torn`,
and a damaged inbox message is skipped and listed by `BlobInbox::torn`. `BlobStore::save_journal`/`load_journal` keep the idempotency `Journal`'s JSON beside the snapshot, one hash-checked blob per sequence number. Durability is the backend's: `Process` for `fs`, so a power cut
can lose the newest value; see `RegistryBlobs` opened with `durable_records_needs()` (Workspace records paragraph above) for the Unix and Windows backend that does not. **Which to use:** `BlobStore`/`BlobInbox` over `RegistryBlobs` opened with `durable_records_needs()` when a power cut must not lose the newest value, over `PersistBlobs` or any `KeyedBlobs` otherwise. `FileStore` and `FileInbox` are removed (`docs/PERSIST-MIGRATION.md` 8).

Licensed under either of the Apache License, Version 2.0 (`LICENSE-APACHE`) or the MIT licence (`LICENSE-MIT`), at your
option.
