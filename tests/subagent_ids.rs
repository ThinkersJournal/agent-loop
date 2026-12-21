// SPDX-License-Identifier: MIT OR Apache-2.0
//! A sub-agent's session id is `<parent>/<tool call id>` (`docs/SUBAGENTS.md` section 3), and the call id is a string the model's
//! provider chose. Over the blob-backed stores (the snapshot store and the record log) such an id is stored under a name with no
//! path separator and no `.`, so it cannot leave its directory, and two different ids never share a name.
use agent_loop::{BlobStore, KeyedBlobs, MemoryBlobs, RecordLog, Records, SessionStore};

const IDS: &[&str] = &[
    "parent/call_1",
    "parent/../../etc/passwd",
    "parent/..",
    "parent\\..\\x",
    "Parent/Call_1",
    "parent/call%5F1",
    "parent/call_1 ",
    "parent/ca\u{0}ll",
    "parent/é",
];

fn every_key_is_one_plain_name(blobs: &MemoryBlobs, root: &str) {
    let keys = blobs.list("").unwrap();
    assert!(!keys.is_empty(), "the control: something was stored");
    for k in keys {
        let parts: Vec<&str> = k.split('/').collect();
        assert_eq!(parts.len(), 3, "{k}: root, one session name, one file");
        assert_eq!(parts[0], root, "{k}");
        assert!(parts[1].starts_with("s_"), "{k}");
        assert!(
            !k.contains("..") && !k.contains('\\') && !k.contains('\u{0}'),
            "{k}"
        );
    }
}

#[test]
fn a_session_id_with_separators_or_dots_is_one_plain_name_in_the_snapshot_store() {
    let blobs = MemoryBlobs::new();
    let mut s = BlobStore::new(blobs.clone());
    for (i, id) in IDS.iter().enumerate() {
        assert_eq!(s.save(id, 0, &format!("snap-{i}")).unwrap(), 1, "{id:?}");
    }
    // Each id reads back its own snapshot: no two shared a name.
    for (i, id) in IDS.iter().enumerate() {
        assert_eq!(
            s.load(id).unwrap(),
            Some((1, format!("snap-{i}"))),
            "{id:?}"
        );
    }
    every_key_is_one_plain_name(&blobs, "snap");
}

#[test]
fn a_session_id_with_separators_or_dots_is_one_plain_name_in_the_record_log() {
    let blobs = MemoryBlobs::new();
    let log = RecordLog::new(blobs.clone());
    for (i, id) in IDS.iter().enumerate() {
        log.append(id, &format!("{{\"n\":{i}}}")).unwrap();
    }
    for (i, id) in IDS.iter().enumerate() {
        let l = log.list(id).unwrap();
        assert_eq!(l.records.len(), 1, "{id:?}");
        assert_eq!(l.records[0].body, format!("{{\"n\":{i}}}"), "{id:?}");
    }
    let keys = blobs.list("").unwrap();
    assert!(!keys.is_empty());
    for k in &keys {
        assert!(!k.contains("..") && !k.contains('\\'), "{k}");
        assert_eq!(
            k.split('/').filter(|p| p.starts_with("s_")).count(),
            1,
            "{k}: the id is one name"
        );
    }
}

#[test]
fn an_empty_session_id_is_refused() {
    let mut s = BlobStore::new(MemoryBlobs::new());
    assert!(s.save("", 0, "x").is_err());
}
