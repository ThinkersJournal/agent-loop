kind: **BREAKING**: the `persistant` feature needs `persistant` 0.19
---
The optional dependency `persistant` moves from 0.16.16 to 0.19.0. `PersistBlobs::new` takes a `persistant::blocking::Store`, so a host
using the `persistant` feature must open it with 0.19. No source change was needed here; build, clippy and tests pass with all features.
This crate enables no SQL driver and opens no database, so the 0.19.0 TLS-by-default rule for connection strings does not apply to it.

Also: `HANDOFF.md`, a working note, is no longer tracked; `.gitignore` lists it.
