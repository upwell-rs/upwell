//! End-to-end tests of `cargo upwell export` and the tooling document it writes.

use super::support::{cargo_upwell_binary, run_command, run_homeledger};
use crate::common::ledger::LedgerTarget as _;
use crate::common::workspace_root;
use std::process::Command;
use upwell_test_utils::TempFixture;

#[test]
fn inspect_json_and_document_export_are_byte_identical() {
    let workspace = workspace_root();
    let inspect = run_homeledger(&workspace, ["inspect", "--format", "json"]);
    let export = run_homeledger(&workspace, ["export", "--format", "document"]);

    assert!(inspect.status.success());
    assert!(export.status.success());
    assert_eq!(inspect.stdout, export.stdout);
    assert!(inspect.stderr.is_empty());
    assert!(export.stderr.is_empty());

    let document: upwell_tooling_schema::ToolingDocument =
        serde_json::from_slice(&export.stdout).expect("document export parses");

    document.validate().expect("document export validates");
    assert_eq!(
        document.schema,
        upwell_tooling_schema::TOOLING_SCHEMA_VERSION
    );
    assert_eq!(document.identity.application, "homeledger");
    assert!(document.resources.iter().any(|resource| {
        resource.kind == upwell_tooling_schema::ResourceKind::ConfigBinding
            && resource.labels.get("redacted").map(String::as_str) == Some("true")
            && resource.labels.get("value-exported").map(String::as_str) == Some("false")
    }));
}

#[test]
fn envelope_export_preserves_structured_probe_failure_without_stdout_noise() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell export",
        Command::new(binary)
            .arg("export")
            .arg("--manifest-path")
            .arg(workspace.join("Cargo.toml"))
            .arg("--package")
            .arg("upwell")
            .arg("--bin")
            .arg("tooling_probe_fixture")
            .arg("--features")
            .arg("cli,tooling")
            .arg("--format")
            .arg("envelope")
            .current_dir(&workspace),
    );

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());

    let envelope = upwell_tooling_schema::ProbeEnvelope::from_json(
        std::str::from_utf8(&output.stdout).expect("envelope export is UTF-8"),
    )
    .expect("failure envelope validates");

    assert!(!envelope.is_success());
}

#[test]
fn document_export_failure_keeps_stdout_empty() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell export",
        Command::new(binary)
            .arg("export")
            .arg("--manifest-path")
            .arg(workspace.join("Cargo.toml"))
            .arg("--package")
            .arg("upwell")
            .arg("--bin")
            .arg("tooling_probe_fixture")
            .arg("--features")
            .arg("cli,tooling")
            .current_dir(&workspace),
    );

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn document_export_file_matches_stdout_bytes() {
    let workspace = workspace_root();
    let stdout = run_homeledger(&workspace, ["export", "--format", "document"]);
    let fixture = TempFixture::new("cargo-upwell-export");
    let output_path = fixture.child("export.json");
    let binary = cargo_upwell_binary();
    let file = run_command(
        "cargo-upwell file export",
        Command::new(binary)
            .arg("export")
            .arg("--format")
            .arg("document")
            .arg("--output")
            .arg(&output_path)
            .target_ledger(&workspace)
            .current_dir(&workspace),
    );
    let file_bytes = std::fs::read(&output_path).expect("file export is readable");

    assert!(stdout.status.success());
    assert!(file.status.success());
    assert!(file.stdout.is_empty());
    assert!(file.stderr.is_empty());
    assert_eq!(file_bytes, stdout.stdout);
}

#[cfg(unix)]
#[test]
fn replacing_export_preserves_existing_file_permissions() {
    use std::os::unix::fs::PermissionsExt as _;

    let workspace = workspace_root();
    let fixture = TempFixture::new("cargo-upwell-private-export");
    let output_path = fixture.write("export.json", b"previous");

    std::fs::set_permissions(&output_path, std::fs::Permissions::from_mode(0o600))
        .expect("private permissions apply");

    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell private file export",
        Command::new(binary)
            .arg("export")
            .arg("--output")
            .arg(&output_path)
            .target_ledger(&workspace)
            .current_dir(&workspace),
    );
    let mode = std::fs::metadata(&output_path)
        .expect("private export metadata reads")
        .permissions()
        .mode()
        & 0o777;

    assert!(output.status.success());
    assert_eq!(mode, 0o600);
}
