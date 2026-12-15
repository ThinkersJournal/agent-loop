kind: **BREAKING**: `persistant` 0.29.2; records can survive a power cut on Unix; the summary can be kept across a resume
---
New behind the `persistant` feature: `RegistryBlobs` (`KeyedBlobs` over a PersistAnt registry handle the host opened) and
`durable_records_needs()` (the blob operations used by `RecordLog`, `BlobStore` and `BlobInbox`, at `Durability::Machine`).
PersistAnt's `fs-durable` meets them, on Unix only, at its tested scope (ext4 in a Hyper-V guest); Windows is offered nothing.
`persistant` moves from 0.28.5 to 0.29.2 (with its `registry` feature), which a host that passes a `persistant::blocking::Store`
to `PersistBlobs` has to match. Verified by `tests/records.rs`; the power cuts themselves are PersistAnt's, not run here.

New: `Driver::summary_cache` and `Driver::restore_summary` (`SummaryCache`) let a host keep the summariser's summary beside
the session, so a resumed drive does not write it again. A cache whose messages are no longer the start of the transcript, or
that reaches past the cut, is dropped and the summary is written again (`tests/summary.rs`).
