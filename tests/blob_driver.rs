// SPDX-License-Identifier: MIT OR Apache-2.0
//! A real driver that stops, is dropped, and resumes from stored blobs with a durable message.
use std::sync::Arc;

use agent_loop::{
    BlobInbox, BlobStore, Driver, End, Inbox, MemoryBlobs, Model, ToolHost, ToolOutcome,
};
use agent_loop::{Capabilities, ModelError, ModelRequest, ModelStream, ToolDef};
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

#[derive(Clone)]
struct Mock(MockCompletionModel);
impl Model for Mock {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    async fn stream(&self, r: ModelRequest) -> Result<ModelStream, ModelError> {
        Ok(ModelStream::from_rig(self.0.stream(r.into_rig())?))
    }
}
struct NoTools;
impl ToolHost for NoTools {
    fn definitions(&self) -> Vec<ToolDef> {
        vec![]
    }
    async fn call(&mut self, _: &str, _: &str, _: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("no tools")
    }
}
fn spec() -> agent_loop::RunConfig {
    agent_loop::RunConfig::new().max_turns(4)
}
fn text_turn() -> Mock {
    Mock(MockCompletionModel::from_stream_turns([vec![
        E::text("done"),
        E::final_response_with_total_tokens(1),
    ]]))
}

#[tokio::test]
async fn a_driver_resumes_from_blobs_with_a_durable_message() {
    let blobs = MemoryBlobs::new();
    // First "process": the supervisor queues a message and asks for a stop before the first model call, so the run is saved
    // holding the message and nothing else has happened.
    {
        let mut drv = Driver::new(
            "sess",
            text_turn(),
            NoTools,
            BlobStore::new(blobs.clone()),
            spec(),
        )
        .with_inbox(Arc::new(BlobInbox::new(blobs.clone())));
        drv.control().inject_durable("FROM-DISK").unwrap();
        drv.control().stop_soft();
        let mut run = drv.open("the task", 4).unwrap();
        assert_eq!(drv.drive(&mut run).await.unwrap(), End::Stopped);
    }
    // Second "process": new instances on the same directories finish the run, and the model sees the message.
    let m = text_turn();
    let inbox = Arc::new(BlobInbox::new(blobs.clone()));
    let mut drv = Driver::new(
        "sess",
        m.clone(),
        NoTools,
        BlobStore::new(blobs.clone()),
        spec(),
    )
    .with_inbox(inbox.clone());
    let mut run = drv.open("ignored", 4).unwrap();
    assert_eq!(drv.drive(&mut run).await.unwrap(), End::Done("done".into()));
    let req = format!("{:?}", m.0.requests()[0]);
    assert!(
        req.contains("FROM-DISK") && req.contains("the task"),
        "{req}"
    );
    assert!(inbox.pending("sess").unwrap().is_empty());
}
