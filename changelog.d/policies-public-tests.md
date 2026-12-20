Tests for `NetworkPolicy`, `SecretPolicy`, their error types and `FileStamp` through the public API (`tests/policies_public.rs`).

Doc comments: `End::Done` says what its string is; `SessionError`, `Model` and `Sandbox` are described by what they do.

The crate-level docs are rewritten to describe what the crate does now, with a first run as a doctest; `BlobStore::new` is documented.

A workflow, `live-spawn`, runs the live antspawn test on a self-hosted runner (push to main and manual dispatch only), building `spawn` from a pinned antspawn commit.
