//! End-to-end tests of `cargo upwell graph`.

use super::support::{cargo_upwell_binary, run_command, run_homeledger};
use crate::common::workspace_root;
use std::process::Command;

#[test]
fn graph_renders_every_format_from_homeledger_without_stderr_noise() {
    let workspace = workspace_root();

    for (format, prefix) in [
        ("text", "Application\n  name: homeledger"),
        ("mermaid", "flowchart LR\n"),
        ("dot", "digraph upwell {\n"),
        ("json", "{\"schema\":"),
    ] {
        let output = run_homeledger(&workspace, ["graph", "--format", format]);

        assert!(
            output.status.success(),
            "graph {format} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.starts_with(prefix.as_bytes()));
        assert!(output.stderr.is_empty());
        assert!(!output.stdout.windows(2).any(|bytes| bytes == b"\x1b["));
    }
}

#[test]
fn graph_selectors_filter_homeledger_and_preserve_repeated_values() {
    let workspace = workspace_root();
    let output = run_homeledger(
        &workspace,
        [
            "graph",
            "--format",
            "json",
            "--family",
            "composition",
            "--direction",
            "downstream",
            "--plugin",
            "homeledger/audit-policy-compliance",
            "--resource",
            "plugin-slot:homeledger/audit-policy",
        ],
    );

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    let graph: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("graph JSON parses");

    assert_eq!(graph["family"], "composition");
    assert_eq!(graph["direction"], "downstream");
    assert!(
        graph["roots"]
            .as_array()
            .is_some_and(|roots| roots.len() == 2)
    );
    assert!(graph["nodes"].as_array().is_some_and(|nodes| {
        nodes
            .iter()
            .any(|node| node["id"] == "plugin:homeledger/audit-policy-household")
    }));
}

#[test]
fn graph_resource_selector_with_commas_is_not_split() {
    let workspace = workspace_root();
    let output = run_homeledger(
        &workspace,
        ["graph", "--format", "json", "--resource", "missing,a,b"],
    );

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());

    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("resource selector 'missing,a,b' was not found"));
    assert!(!stderr.contains("resource selector 'missing' was not found"));
}

#[test]
fn machine_graph_rejects_forced_color_and_pager() {
    let workspace = workspace_root();
    let output = run_homeledger(
        &workspace,
        [
            "graph", "--format", "json", "--color", "always", "--pager", "always",
        ],
    );

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not support `--color always`"));
}

#[test]
fn graph_preparation_failure_emits_incomplete_diagnostic_json_only_to_stdout() {
    let workspace = workspace_root();
    let binary = cargo_upwell_binary();
    let output = run_command(
        "cargo-upwell graph",
        Command::new(binary)
            .arg("graph")
            .arg("--format")
            .arg("json")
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
    assert!(output.stderr.is_empty());

    let graph: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("failure graph JSON parses");

    assert_eq!(graph["complete"], false);
    assert!(graph["failure_phase"].is_null());
    assert_eq!(graph["diagnostics"][0]["code"], "upwell/tooling-panic");
    assert!(
        graph["diagnostics"][0]["resources"]
            .as_array()
            .is_some_and(|resources| {
                !resources.is_empty()
                    && resources.iter().all(|resource| {
                        graph["nodes"]
                            .as_array()
                            .is_some_and(|nodes| nodes.iter().any(|node| node["id"] == *resource))
                    })
            })
    );
    assert!(graph["edges"].as_array().is_some_and(Vec::is_empty));
}
