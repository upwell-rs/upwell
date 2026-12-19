//! Compile-fail coverage for the RPC macros (`#[service]`, `#[handlers]`): each case under
//! `tests/ui` documents its diagnostic in a `.stderr` snapshot.

#[test]
fn invalid_protocol_declarations_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/*.rs");
}
