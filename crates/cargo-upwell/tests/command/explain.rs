//! End-to-end tests of `cargo upwell explain`.

use super::support::run_homeledger;
use crate::common::workspace_root;

#[test]
fn explain_resolves_exact_id_and_unique_name_in_both_formats() {
    let workspace = workspace_root();
    let exact = run_homeledger(
        &workspace,
        [
            "explain",
            "plugin:homeledger/audit-policy-compliance",
            "--format",
            "text",
        ],
    );
    let unique_name = run_homeledger(
        &workspace,
        ["explain", "TestConnection", "--format", "json"],
    );

    assert!(exact.status.success());
    assert!(exact.stderr.is_empty());
    assert!(
        String::from_utf8_lossy(&exact.stdout)
            .contains("id: plugin:homeledger/audit-policy-compliance")
    );
    assert!(String::from_utf8_lossy(&exact.stdout).contains("CLI Provider Ownership"));
    assert!(unique_name.status.success());
    assert!(unique_name.stderr.is_empty());

    let explanation: serde_json::Value =
        serde_json::from_slice(&unique_name.stdout).expect("explanation JSON parses");

    assert_eq!(
        explanation["resource"]["id"],
        "scope:upwell-test/connection"
    );
    assert!(!unique_name.stdout.windows(2).any(|bytes| bytes == b"\x1b["));
}

#[test]
fn missing_and_ambiguous_explanations_are_misuse_with_empty_stdout() {
    let workspace = workspace_root();
    let missing = run_homeledger(
        &workspace,
        ["explain", "missing,resource", "--format", "json"],
    );
    let ambiguous = run_homeledger(&workspace, ["explain", "DatabaseConfig"]);

    assert_eq!(missing.status.code(), Some(2));
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing,resource"));
    assert_eq!(ambiguous.status.code(), Some(2));
    assert!(ambiguous.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&ambiguous.stderr);

    assert!(stderr.contains("is ambiguous"));
    assert!(stderr.contains("candidates:"));
    assert!(stderr.contains("config-binding:"));
}
