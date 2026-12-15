# agent-loop

An agent loop core in Rust. Early and not published (`publish = false`, version 0.x).

It drives rig-agent's serialisable, sans-I/O run state machine behind our own seams: a `Driver` over a `Model`, a `ToolHost`
and a `SessionStore`, with a durable `Inbox`, typed `Event`s, `Hook`s, a `ContextPolicy`, an idempotency `Journal`, and the
workspace modes and change-set write-back that `docs/SANDBOX.md` describes. The run handle (`Run`) and its settings
(`RunConfig`) are our own types.

**Saved sessions are engine-specific.** What a `SessionStore` holds is rig-agent's serialised run, in its own format version, so
a session saved by this driver cannot be resumed by a driver built on another engine. A fallback to goose-agent would cover new
sessions only. The traits `Model`, `ToolHost` and `ContextPolicy` still name rig-core types; `docs/WRAP.md` says what wrapping
them would cost and why that waits for a consumer.

**Workspace records** (`docs/RUN-RECORD.md`): the log and its resume fold exist (`RecordLog`, `ResumeFacts`; PersistAnt storage behind the
`persistant` feature), and `write_back_recorded` / `recover_unfinished` write and settle them, `check_resume` reads them at resume, and `RecordedWriteBackTool` is the write-back tool that keeps them (`WriteBackTool` does not). The guarantee is *detect, not survive*: a
record is stored through PersistAnt with a hash, so a record damaged by a crash or power cut is reported as torn, never trusted, but
over PersistAnt `fs` a record is not promised to survive a power cut. On **Unix**, a host that opens a backend meeting
`durable_records_needs()` (PersistAnt's `fs-durable`) and passes it to `RegistryBlobs` gets records, snapshots and messages that
survive a power cut at the scope PersistAnt tested: ext4 in a Hyper-V guest. NTFS, macOS, host power loss and the disk's cache are
unverified, and Windows is offered nothing. A lost final record cannot be detected.

**Sessions and inbox through PersistAnt:** `BlobStore` (a `SessionStore`) and `BlobInbox` (an `Inbox`) work over any `KeyedBlobs`
(PersistAnt `fs` with the `persistant` feature). Values are hash-checked; a damaged snapshot fails closed until `BlobStore::clear_torn`,
and a damaged inbox message is skipped and listed by `BlobInbox::torn`. `BlobStore::save_journal`/`load_journal` keep the idempotency `Journal`'s JSON beside the snapshot, one hash-checked blob per sequence number. Durability is the backend's: `Process` for `fs`, so a power cut
can lose the newest value; see `RegistryBlobs` above for the Unix backend that does not. **Which to use:** `BlobStore`/`BlobInbox` by default; `FileStore`/`FileInbox` when a power cut must not lose
the newest value (they flush with `sync_all` first; not power-cut tested). `fs-durable` covers Unix only, so they stay until the PM rules
on removing them (`docs/PERSIST-MIGRATION.md` 7 and 8).

Licensed under either of the Apache License, Version 2.0 (`LICENSE-APACHE`) or the MIT licence (`LICENSE-MIT`), at your
option.
