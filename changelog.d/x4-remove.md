kind: **BREAKING**: `RunConfig::max_turns` removed
---
Removed `RunConfig::max_turns`; the turn limit is the argument to `Driver::open`. `tests/maxturns.rs` pins that the `open` argument is the limit. Callers drop the `.max_turns(n)` call from their `RunConfig`; `UPGRADING.md` has the entry.
