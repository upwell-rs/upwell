//! End-to-end tests of `cargo upwell inspect` and its component renderers.

use super::support::{cargo_upwell_binary, run_command};
use crate::common::ledger::LedgerTarget as _;
use crate::common::workspace_root;
use std::process::Command;
use upwell_test_utils::TempFixture;

#[test]
fn inspect_filters_are_rejected_for_canonical_json() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell inspect",
        Command::new(binary)
            .args(["inspect", "--format", "json", "--kind", "component"])
            .arg("--manifest-path")
            .arg(workspace.join("does-not-exist/Cargo.toml"))
            .current_dir(&workspace),
    );

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn configured_component_format_executes_end_to_end() {
    let workspace = workspace_root();
    let fixture = TempFixture::new("cargo-upwell-component-command");
    let component =
        workspace.join("crates/cargo-upwell/tests/fixtures/renderer/no-claims.component.wasm");
    let component = toml::Value::String(component.display().to_string()).to_string();
    fixture.write(
        "catalog.toml",
        format!(
            r#"schema = "1"

[[entries]]
type = "renderer"
id = "test/custom"
component = {component}
commands = ["inspect"]
format = "custom"
media-type = "text/plain"
utf8 = true
"#
        ),
    );
    let output = run_command(
        "cargo-upwell component renderer",
        Command::new(cargo_upwell_binary())
            .args(["inspect", "--format", "custom"])
            .target_ledger(&workspace)
            .env("UPWELL_CATALOG_PATH", fixture.child("catalog.toml"))
            .current_dir(&workspace),
    );

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        b"fixture output",
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn component_failure_falls_back_to_the_native_command_default() {
    let workspace = workspace_root();
    let fixture = TempFixture::new("cargo-upwell-component-fallback");
    let component = workspace
        .join("crates/cargo-upwell/tests/fixtures/renderer/forbidden-import.component.wasm");
    let component = toml::Value::String(component.display().to_string()).to_string();
    fixture.write(
        "catalog.toml",
        format!(
            r#"schema = "1"

[[entries]]
type = "renderer"
id = "test/forbidden"
component = {component}
commands = ["inspect"]
format = "forbidden"
media-type = "text/plain"
utf8 = true
"#
        ),
    );
    let output = run_command(
        "cargo-upwell component fallback",
        Command::new(cargo_upwell_binary())
            .args(["inspect", "--format", "forbidden"])
            .target_ledger(&workspace)
            .env("UPWELL_CATALOG_PATH", fixture.child("catalog.toml"))
            .current_dir(&workspace),
    );

    assert!(output.status.success());
    assert!(
        std::str::from_utf8(&output.stdout)
            .expect("fallback is UTF-8")
            .contains("Application")
    );
    let stderr = std::str::from_utf8(&output.stderr).expect("diagnostic is UTF-8");
    assert!(stderr.contains("imports forbidden host capability"));
    assert!(stderr.contains("falling back to `upwell/inspect-text`"));
}
