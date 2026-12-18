kind: docs: a runnable quickstart example and a README pointer; two findings from the fresh-eyes trial
---
`examples/quickstart.rs` drives a `Driver` over a scripted model (rig-core test mock) and one tool, with a `TokenCap`; `cargo run --example quickstart` prints the answer and the events. The README links it. Findings recorded in ROADMAP W10: only a rig-backed `Model` can be built, and a provider reporting only `total_tokens` gives unknown spend, so `TokenCap` never stops on it. Verified by running the example.
