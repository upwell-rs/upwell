//! Compile-fail coverage for every invalid form of a spec and its implementation: each case under `tests/ui/spec`
//! and `tests/ui/spec_impl` documents its diagnostic in a `.stderr` snapshot, as does the one under
//! `tests/ui/spec_instance` that is reported only when a program is built.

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
