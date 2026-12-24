//! Compile-fail coverage for every invalid form of a spec and its implementation: each case under `tests/ui/spec`
//! and `tests/ui/spec_impl` documents its diagnostic in a `.stderr` snapshot.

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
