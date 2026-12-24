//! Compile-fail coverage for every invalid form of a spec: each case under `tests/ui/spec`
//! documents its diagnostic in a `.stderr` snapshot.

#[test]
fn invalid_specs_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/spec/*.rs");
}
