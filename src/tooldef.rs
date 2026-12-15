// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a [`ToolHost`](crate::ToolHost) offers and what a [`Model`](crate::Model) can do, as our own types
//! (`docs/WRAP.md`, stage 2). The driver converts them to the engine's at the edge.

use std::sync::Arc;

use rig_core::completion::{ProviderCapabilities, ToolDefinition};
use rig_core::message::{EmptyToolName, ToolName};

/// A tool the model may call. The name must not be empty: the drive fails, before the model is called, if it is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ToolDef {
    /// The name the model calls it by.
    pub name: String,
    /// Sent to the model.
    pub description: String,
    /// JSON Schema of the arguments.
    pub parameters: serde_json::Value,
}

impl ToolDef {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        parameters: serde_json::Value,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            parameters,
        }
    }

    pub(crate) fn from_engine(d: &ToolDefinition) -> Self {
        Self::new(d.name.as_str(), d.description.clone(), d.parameters.clone())
    }

    pub(crate) fn into_engine(self) -> Result<Arc<ToolDefinition>, EmptyToolName> {
        Ok(Arc::new(ToolDefinition::new(
            ToolName::new(self.name)?,
            self.description,
            self.parameters,
        )))
    }
}

/// What a model can do, as far as preparing a request needs to know. The default claims nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Capabilities {
    /// Native structured output still works while tools are offered.
    pub composes_native_output_with_tools: bool,
    /// The model answers a forced tool choice with an error.
    pub rejects_forced_tool_choice: bool,
}

impl Capabilities {
    pub fn with_native_output_tool_composition(mut self, supported: bool) -> Self {
        self.composes_native_output_with_tools = supported;
        self
    }

    pub fn with_forced_tool_choice_rejected(mut self, rejected: bool) -> Self {
        self.rejects_forced_tool_choice = rejected;
        self
    }

    pub(crate) fn to_engine(self) -> ProviderCapabilities {
        ProviderCapabilities::new()
            .with_native_output_tool_composition(self.composes_native_output_with_tools)
            .with_forced_tool_choice_rejected(self.rejects_forced_tool_choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_capability_reaches_the_engine_on_its_own() {
        let a = Capabilities::default()
            .with_native_output_tool_composition(true)
            .to_engine();
        assert!(a.composes_native_output_with_tools && !a.rejects_forced_tool_choice);
        let b = Capabilities::default()
            .with_forced_tool_choice_rejected(true)
            .to_engine();
        assert!(!b.composes_native_output_with_tools && b.rejects_forced_tool_choice);
    }
}
