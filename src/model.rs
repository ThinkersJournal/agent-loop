// SPDX-License-Identifier: MIT OR Apache-2.0
//! What crosses the [`Model`](crate::Model) seam (`docs/WRAP.md`, stage 3): our own request, stream and error.
//!
//! Each holds the engine's value and does not convert it. A `Model` backed by rig takes the request out with
//! [`ModelRequest::into_rig`] and puts rig's reply back with [`ModelStream::from_rig`]; those three conversions are the
//! only places rig's types show. A model that is not rig's cannot yet build a [`ModelStream`] of its own.

use rig_core::completion::CompletionRequest;
use rig_core::error::ProviderError;
use rig_core::streaming::CompletionStream;

use crate::message::Message;
use crate::tooldef::ToolDef;

/// One model call.
#[derive(Debug, Clone)]
pub struct ModelRequest(pub(crate) CompletionRequest);

impl ModelRequest {
    /// The messages to send, oldest first, the prompt last.
    pub fn messages(&self) -> Vec<Message> {
        self.0.chat_history.iter().cloned().map(Message).collect()
    }

    /// The tools offered.
    pub fn tools(&self) -> Vec<ToolDef> {
        self.0
            .tools
            .iter()
            .map(|t| ToolDef::from_engine(t))
            .collect()
    }

    /// The whole request, for a model backed by rig.
    pub fn into_rig(self) -> CompletionRequest {
        self.0
    }
}

/// A streamed reply.
pub struct ModelStream(pub(crate) CompletionStream);

impl ModelStream {
    pub fn from_rig(stream: CompletionStream) -> Self {
        Self(stream)
    }
}

/// Why a model call could not be opened.
#[derive(Debug)]
pub struct ModelError(ProviderError);

impl From<ProviderError> for ModelError {
    fn from(e: ProviderError) -> Self {
        Self(e)
    }
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ModelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}
