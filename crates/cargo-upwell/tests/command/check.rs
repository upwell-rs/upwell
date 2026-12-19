//! End-to-end tests of `cargo upwell check` and `doctor`, and of command-line misuse.

use super::support::{cargo_upwell_binary, run_command};
use crate::common::ledger::LedgerTarget as _;
use crate::common::workspace_root;
use std::process::Command;

#[test]
fn cargo_subcommand_reports_the_live_homeledger_application() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell command",
        Command::new(binary)
            .arg("upwell")
            .arg("check")
            .target_ledger(&workspace)
            .current_dir(&workspace),
    );

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("command output is UTF-8");

    assert!(stdout.contains("Application homeledger (homeledger/ledger)"));
    assert!(stdout.contains(concat!("Framework Upwell ", env!("CARGO_PKG_VERSION"))));
    assert!(stdout.contains("cargo upwell check passed"));
    assert!(output.stderr.is_empty());
}

#[test]
fn commands_run_from_the_selected_crate_with_workspace_relative_defaults() {
    let example = workspace_root().join("crates/cargo-upwell/tests/fixtures/ledger");
    let binary = cargo_upwell_binary();

    for command in ["check", "doctor"] {
        let output = run_command(
            "cargo-upwell command",
            Command::new(&binary).arg(command).current_dir(&example),
        );

        assert!(
            output.status.success(),
            "{command} failed: {}",
            String::from_utf8_lossy(&output.stdout)
        );

        let stdout = String::from_utf8(output.stdout).expect("command output is UTF-8");

        assert!(stdout.contains("Application homeledger (homeledger/ledger)"));
        assert!(stdout.contains(&format!("cargo upwell {command} passed")));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn json_validation_failure_uses_the_stable_exit_code_and_diagnostic() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell command",
        Command::new(binary)
            .arg("check")
            .arg("--manifest-path")
            .arg(workspace.join("Cargo.toml"))
            .arg("--package")
            .arg("upwell")
            .arg("--bin")
            .arg("tooling_probe_fixture")
            .arg("--features")
            .arg("cli,tooling")
            .arg("--format")
            .arg("json")
            .current_dir(&workspace),
    );

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());

    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("JSON report parses");

    assert_eq!(
        report["schema"],
        upwell_tooling_schema::TOOLING_SCHEMA_VERSION.to_string()
    );
    assert_eq!(report["outcome"], "validation-failure");
    assert_eq!(report["exit_code"], 1);
    assert_eq!(report["diagnostics"][0]["code"], "upwell/tooling-panic");
}

#[test]
fn invalid_command_uses_the_stable_misuse_exit_code() {
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell command",
        Command::new(binary).arg("unknown-command"),
    );

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
