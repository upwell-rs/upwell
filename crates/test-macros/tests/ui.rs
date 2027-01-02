//! Compile-fail coverage for every invalid form of a spec and its implementation: each case under `tests/ui/spec`
//! and `tests/ui/spec_impl` documents its diagnostic in a `.stderr` snapshot, as does the one under
//! `tests/ui/spec_instance` that is reported only when a program is built.
//!
//! A crate that declares one spec feature and not the other is a fixture crate under
//! `tests/fixtures/`, checked by cargo: a trybuild case has the features of this package.

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn invalid_specs_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/spec/*.rs");
}

#[test]
fn invalid_spec_impls_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/spec_impl/*.rs");
}

/// A client checks its instance when code is generated for it, which `cargo check` never does: the
/// case that passes makes trybuild build the one that fails.
#[test]
fn a_client_takes_only_an_instance_of_its_own_spec() {
    let cases = trybuild::TestCases::new();

    cases.pass("tests/ui/spec_instance/own_spec.rs");
    cases.compile_fail("tests/ui/spec_instance/another_spec.rs");
}

#[test]
fn a_client_of_an_implementation_needs_the_client_feature() {
    let diagnostics = check_fixture("spec-client-undeclared");

    assert!(
        diagnostics.contains("error: unexpected `cfg` condition value: `client`\n"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("help: consider adding `client` as a feature in `Cargo.toml`"),
        "{diagnostics}"
    );
    assert!(
        diagnostics
            .contains("could not compile `spec-client-undeclared` (lib) due to 1 previous error"),
        "{diagnostics}"
    );
}

#[test]
fn a_client_of_an_implementation_needs_the_server_feature() {
    let diagnostics = check_fixture("spec-server-undeclared");

    assert!(
        diagnostics.contains("error: unexpected `cfg` condition value: `server`\n"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("help: consider adding `server` as a feature in `Cargo.toml`"),
        "{diagnostics}"
    );
    assert!(
        diagnostics
            .contains("could not compile `spec-server-undeclared` (lib) due to 1 previous error"),
        "{diagnostics}"
    );
}

/// The diagnostics of `cargo check` on the fixture crate `name`, which must not compile. The fixture
/// takes the versions of the workspace's lockfile, as a trybuild project does, so that it resolves
/// offline.
fn check_fixture(name: &str) -> String {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = workspace.join("tests/fixtures").join(name);

    fs::copy(workspace.join("Cargo.lock"), fixture.join("Cargo.lock"))
        .expect("the lockfile of the workspace is copied to the fixture");

    let output = Command::new(env!("CARGO"))
        .args(["check", "--offline", "--color", "never", "--target-dir"])
        .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixtures"))
        .current_dir(&fixture)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("cargo runs");
    let diagnostics = String::from_utf8_lossy(&output.stderr).into_owned();

    assert!(!output.status.success(), "{name} compiled:\n{diagnostics}");

    diagnostics
}
