kind: **BREAKING**: `ToolHost`, `Model` and `ContextPolicy` use our own types
---
`ToolHost::definitions` returns `Vec<ToolDef>` (was `Vec<Arc<rig_core::completion::ToolDefinition>>`) and
`Model::capabilities` returns `Capabilities` (was `rig_core::completion::ProviderCapabilities`); `docs/WRAP.md`, stage 2.
Build a definition with `ToolDef::new(name, description, parameters)`; a `Model` that wraps a rig model copies the two
capability fields with `Capabilities::with_native_output_tool_composition` and `with_forced_tool_choice_rejected`.
rig's tool annotations have no counterpart: `ToolDef` does not carry them. An empty tool name now fails the drive, before
the model is called. Verified by `tests/tooldef.rs` and the unit test in `src/tooldef.rs`.

`ContextPolicy::shape` takes `&[Message]` and returns `Option<Vec<Message>>` (was rig's `Arc<Message>`). `Message` holds the
engine's message unconverted and exposes `role`, `text`, `tool_calls` and `tool_results`; build one with `Message::system`,
`user` or `assistant`. Verified by `tests/context.rs`.

`Model::stream` takes `ModelRequest` and returns `Result<ModelStream, ModelError>`. A rig-backed `Model` becomes
`Ok(ModelStream::from_rig(model.stream(request.into_rig())?))`. A model that is not rig's cannot yet build a `ModelStream`.
