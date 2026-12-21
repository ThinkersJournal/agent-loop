// SPDX-License-Identifier: MIT OR Apache-2.0
//! `NetworkPolicy`, `SecretPolicy` and `FileStamp` through the public API only: as hooks that refuse a call, as loaders
//! that refuse a bad file, and as the stamp a manifest carries. Each refusal test also checks an allowed call, so a hook
//! that refuses everything fails.
use agent_loop::{
    FileStamp, Hook, NetworkPolicy, NetworkPolicyError, SecretPolicy, SecretPolicyError, ToolCall,
    ToolDecision,
};
use serde_json::json;

const NET: &str = r#"
[[network]]
deny = ["169.254.169.254"]
justification = "metadata service"
match = ["curl http://169.254.169.254/latest"]
not_match = ["curl https://crates.io/a"]
"#;

const SECRET: &str = r#"
[[secret]]
names = ["GITHUB_TOKEN"]
justification = "a run never reads a credential"
match = ["echo $GITHUB_TOKEN"]
not_match = ["cargo build"]
"#;

fn decide(h: &mut dyn Hook, cmd: &str) -> ToolDecision {
    let args = json!({ "command": cmd });
    h.before_tool(ToolCall {
        id: "1",
        name: "bash",
        args: &args,
    })
}

fn is_deny(d: &ToolDecision) -> bool {
    matches!(d, ToolDecision::Deny(_))
}

#[test]
fn network_policy_denies_a_listed_host_and_lets_another_through() {
    let mut p = NetworkPolicy::from_toml(NET).unwrap();
    let bad = decide(&mut p, "curl http://169.254.169.254/latest");
    match bad {
        ToolDecision::Deny(why) => assert!(why.contains("metadata service"), "{why}"),
        _ => panic!("expected a denial"),
    }
    assert!(!is_deny(&decide(&mut p, "curl https://crates.io/a")));
    assert!(p.check_text("curl http://169.254.169.254/x").is_some());
    assert!(p.check_text("ls -la").is_none());
}

#[test]
fn network_policy_refuses_a_file_whose_examples_disagree_with_its_rule() {
    let wrong = NET.replace(
        "not_match = [\"curl https://crates.io/a\"]",
        "not_match = [\"curl http://169.254.169.254/x\"]",
    );
    let err = NetworkPolicy::from_toml(&wrong)
        .err()
        .expect("must not load");
    assert!(matches!(err, NetworkPolicyError::Rule(_)), "{err}");
    assert!(!err.to_string().is_empty());
    assert!(NetworkPolicy::from_toml("this is [not toml").is_err());
}

#[test]
fn secret_policy_denies_a_named_secret_and_lets_another_command_through() {
    let mut p = SecretPolicy::from_toml(SECRET).unwrap();
    match decide(&mut p, "echo $GITHUB_TOKEN") {
        ToolDecision::Deny(why) => assert!(why.contains("a run never reads a credential"), "{why}"),
        _ => panic!("expected a denial"),
    }
    assert!(!is_deny(&decide(&mut p, "cargo build")));
    assert!(p.check_text("printenv github_token").is_some());
    assert!(p.check_text("echo $GITHUB_TOKEN_FILE").is_none());
}

#[test]
fn secret_policy_refuses_a_rule_with_no_justification_or_no_names() {
    let blank = SECRET.replace("a run never reads a credential", " ");
    let err = SecretPolicy::from_toml(&blank)
        .err()
        .expect("must not load");
    assert!(matches!(err, SecretPolicyError::Rule(_)), "{err}");
    assert!(SecretPolicy::from_toml(&SECRET.replace("[\"GITHUB_TOKEN\"]", "[]")).is_err());
    assert!(matches!(
        SecretPolicy::from_toml("this is [not toml").err().unwrap(),
        SecretPolicyError::Toml(_)
    ));
}

#[test]
fn a_file_stamp_is_the_size_and_a_content_hash_that_differ_with_the_bytes() {
    let a = FileStamp::of(b"hello");
    assert_eq!(a.size, 5);
    assert_eq!(a, FileStamp::of(b"hello"));
    let b = FileStamp::of(b"hellp");
    assert_eq!(b.size, 5);
    assert_ne!(a.hash, b.hash, "same size, different bytes");
    assert_ne!(FileStamp::of(b"").hash, a.hash);
    assert_eq!(FileStamp::of(b"").size, 0);
}
