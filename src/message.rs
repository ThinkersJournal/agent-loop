// SPDX-License-Identifier: MIT OR Apache-2.0
//! Our own [`Message`]: what a [`ContextPolicy`](crate::ContextPolicy) reads and returns (`docs/WRAP.md`, stage 3).
//!
//! It holds the engine's message and does not convert it, so nothing is lost on the way through: provider items, reasoning
//! blocks, media and call ids reach the model exactly as the run holds them. What we expose is what a policy needs to decide.

use std::sync::Arc;

use rig_core::message::{AssistantContent, Message as Inner, UserContent};

/// One message of a transcript. Cheap to clone.
#[derive(Clone, Debug, PartialEq)]
pub struct Message(pub(crate) Arc<Inner>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

/// A tool call an assistant message asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageToolCall {
    pub call_id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// A tool result carried by a user message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageToolResult {
    /// The [`MessageToolCall::call_id`] it answers.
    pub call_id: String,
    pub name: String,
    /// Text and JSON content; an image reads as `[image]`.
    pub text: String,
    pub is_error: bool,
}

impl Message {
    pub fn system(text: impl Into<String>) -> Self {
        Self::wrap(Inner::system(text))
    }

    pub fn user(text: impl Into<String>) -> Self {
        Self::wrap(Inner::user(text))
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self::wrap(Inner::assistant(text))
    }

    pub(crate) fn wrap(inner: Inner) -> Self {
        Self(Arc::new(inner))
    }

    pub fn role(&self) -> Role {
        match &*self.0 {
            Inner::System { .. } => Role::System,
            Inner::User { .. } => Role::User,
            Inner::Assistant(_) => Role::Assistant,
        }
    }

    /// The text parts, concatenated. Tool calls, tool results, reasoning and media are not text.
    pub fn text(&self) -> String {
        match &*self.0 {
            Inner::System { content } => content.clone(),
            Inner::User { content } => content
                .iter()
                .filter_map(|c| match c {
                    UserContent::Text(t) => Some(t.text.as_str()),
                    _ => None,
                })
                .collect(),
            Inner::Assistant(a) => a.text(),
        }
    }

    pub fn tool_calls(&self) -> Vec<MessageToolCall> {
        let Inner::Assistant(a) = &*self.0 else {
            return Vec::new();
        };
        a.content
            .iter()
            .filter_map(AssistantContent::as_tool_call)
            .map(|c| MessageToolCall {
                call_id: c.id.wire().into_owned(),
                name: c.function.name.as_str().to_owned(),
                arguments: c.function.arguments_value(),
            })
            .collect()
    }

    pub fn tool_results(&self) -> Vec<MessageToolResult> {
        let Inner::User { content } = &*self.0 else {
            return Vec::new();
        };
        content
            .iter()
            .filter_map(|c| match c {
                UserContent::ToolResult(r) => Some(MessageToolResult {
                    call_id: r.call.wire().into_owned(),
                    name: r.name.as_str().to_owned(),
                    text: r.content.iter().map(|p| p.to_text("[image]")).collect(),
                    is_error: r.is_error,
                }),
                _ => None,
            })
            .collect()
    }
}
