kind: test and docs: public-API policy tests, a Unix `ChildLines` test, examples, design text for sub-agents
---
Tests for `NetworkPolicy`, `SecretPolicy`, their error types and `FileStamp` through the public API (`tests/policies_public.rs`).

Doc comments: `End::Done` says what its string is; `SessionError`, `Model` and `Sandbox` are described by what they do.

The crate-level docs are rewritten to describe what the crate does now, with a first run as a doctest; `BlobStore::new` is documented.

A workflow, `live-spawn`, runs the live antspawn test on a self-hosted runner (push to main and manual dispatch only), building `spawn` from a pinned antspawn commit.

Examples `writeback` and `persistent`; `docs/SUBAGENTS.md` (design text for sub-agents) and ROADMAP rows S1-S4 and W14; a Unix test that dropping `ChildLines` waits for the child; the mutation ledger gains the `model.rs` and `driver.rs` re-runs and antspawn's second run.
