kind: feature: SpendPool::reserve and Slice size each sub-agent from what is left after its running siblings
---
`SpendPool::reserve(up_to)` hands a starting child a `Slice` of `min(up_to, remaining)`, which counts against `SpendPool::remaining()` until `Slice::settle(spent)` adds the child's spend and releases it in one step; a slice dropped without settling is charged to the pool whole. `SubAgentTool` takes a slice when it starts a child and settles it when the child ends. Children started one after the other see the same remainder as before. See `docs/SPENDPOOL-SLICES.md`.
