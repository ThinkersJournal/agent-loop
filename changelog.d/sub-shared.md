kind: feature: two agent_run calls in one step run together, each child over its own slice of the parent's cap
---
`SubAgentTool` implements `ToolHost::call_shared`: the `agent_run` calls of one step are in flight together, with hooks, events and recorded answers in call order. Each child takes a `Slice` of the parent's `SpendPool` when it starts, so together the children spend at most what the parent has left plus one call each. A recipe with no `token_cap` takes the whole remainder, so its sibling in the same step is declined. See `docs/SUBAGENTS.md` and `docs/CONCURRENT-CALLS.md`.
