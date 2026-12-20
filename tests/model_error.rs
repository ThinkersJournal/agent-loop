// SPDX-License-Identifier: MIT OR Apache-2.0
//! `ModelError` shows the provider's message and keeps its source chain.

use std::error::Error;
use std::sync::Arc;

use agent_loop::ModelError;
use rig_core::error::ProviderError;

#[test]
fn a_model_error_displays_the_provider_message() {
    let e = ModelError::from(ProviderError::Provider("the-provider-said-this".into()));
    let shown = e.to_string();
    assert!(shown.contains("the-provider-said-this"), "{shown}");
}

#[test]
fn a_model_error_keeps_the_source_of_the_provider_error() {
    let json = serde_json::from_str::<serde_json::Value>("{not json").unwrap_err();
    let provider = ProviderError::Json(Arc::new(json));
    let expected = provider.source().map(|s| s.to_string());
    let e = ModelError::from(provider);
    // Whatever the provider error reports as its source, the wrapper reports the same.
    assert_eq!(e.source().map(|s| s.to_string()), expected);
    assert!(
        expected.is_some(),
        "control: a JSON provider error has a source, so this test can tell `None` apart"
    );
}
