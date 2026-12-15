kind: **BREAKING**: `ToolHost::definitions` and `Model::capabilities` return our own types
---
`ToolHost::definitions` returns `Vec<ToolDef>` (was `Vec<Arc<rig_core::completion::ToolDefinition>>`) and
`Model::capabilities` returns `Capabilities` (was `rig_core::completion::ProviderCapabilities`); `docs/WRAP.md`, stage 2.
Build a definition with `ToolDef::new(name, description, parameters)`; a `Model` that wraps a rig model copies the two
capability fields with `Capabilities::with_native_output_tool_composition` and `with_forced_tool_choice_rejected`.
rig's tool annotations have no counterpart: `ToolDef` does not carry them. An empty tool name now fails the drive, before
the model is called. Verified by `tests/tooldef.rs` and the unit test in `src/tooldef.rs`.
