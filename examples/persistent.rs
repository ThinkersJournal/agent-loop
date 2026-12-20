// SPDX-License-Identifier: MIT OR Apache-2.0
//! A run that survives a restart: a `Driver` over a `BlobStore` on a PersistAnt `fs` store.
//!
//! `cargo run --example persistent --features persistant`
//!
//! PersistAnt is the `persistant` crate on crates.io. You open its blocking `Store` yourself, declaring what the records need
//! (`records_needs()`), and hand it to `PersistBlobs::new`; this crate names no backend. On an `fs` store leave
//! `atomic_write_dir` unset (`records_needs` says why). The store here is a temporary directory; use a directory that
//! lasts. For a store that survives a power cut, open one through the registry with `durable_records_needs()` and use
//! `RegistryBlobs` instead.
//!
//! The "restart" is a second `Driver` built over the same directory with the same session id: `open` loads the saved run, so
//! the second driver needs no model calls to give the same answer.

use agent_loop::{
    BlobStore, Capabilities, Driver, End, Model, ModelError, ModelRequest, ModelStream,
    PersistBlobs, RunConfig, ToolDef, ToolHost, ToolOutcome, records_needs,
};
use persistant::{Config, blocking::Store};
use rig_core::test_utils::{MockCompletionModel, MockStreamEvent as E};

struct Scripted(MockCompletionModel);
impl Model for Scripted {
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
        Vec::new()
    }
    async fn call(&mut self, _id: &str, _name: &str, _args: &serde_json::Value) -> ToolOutcome {
        ToolOutcome::error("no tools")
    }
}

fn store(dir: &std::path::Path) -> BlobStore<PersistBlobs> {
    let opened = Store::open(
        Config::Fs {
            root: dir.to_path_buf(),
            atomic_write_dir: None,
        },
        records_needs(),
    )
    .expect("open the fs store");
    BlobStore::new(PersistBlobs::new(opened))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let dir = std::env::temp_dir().join(format!(
        "agent-loop-persistent-example-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create the directory");

    // First process: one model reply, saved when the run finishes.
    let model = Scripted(MockCompletionModel::from_stream_turns([vec![
        E::text("done"),
        E::final_response(Default::default()),
    ]]));
    let mut first = Driver::new("demo", model, NoTools, store(&dir), RunConfig::new());
    let mut run = first.open("say done", 4).expect("open");
    match first.drive(&mut run).await.expect("drive") {
        End::Done(answer) => println!("first process: {answer}"),
        End::Stopped => println!("first process: stopped"),
    }
    drop(first);

    // After a restart: a new Driver over the same directory and the same session id. The model has no script, so any call
    // to it would fail; the saved run answers.
    let empty = Scripted(MockCompletionModel::from_stream_turns(Vec::<Vec<E>>::new()));
    let mut second = Driver::new("demo", empty, NoTools, store(&dir), RunConfig::new());
    let mut resumed = second.open("say done", 4).expect("open the saved run");
    match second
        .drive(&mut resumed)
        .await
        .expect("drive the saved run")
    {
        End::Done(answer) => println!("after restart: {answer}"),
        End::Stopped => println!("after restart: stopped"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}
