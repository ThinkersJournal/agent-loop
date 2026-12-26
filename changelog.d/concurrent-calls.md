kind: feature: ToolHost::call_shared lets several tool calls of one step run together
---
`ToolHost` gains `call_shared(&self, ..) -> Option<impl Future<Output = ToolOutcome>>`, defaulting to `None`, so existing hosts are unchanged. When a step has two or more calls and the host returns a shared future for the first, the driver runs every allowed call of the step together; `before_tool` hooks, `ToolStarted`/`ToolFinished` events, `after_tool` and the recorded answers stay in call order. See `docs/CONCURRENT-CALLS.md`.
