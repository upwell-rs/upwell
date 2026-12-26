//! Compile-fail coverage for an implementation of a spec whose crate has its `server` feature off.
//! trybuild compiles a case with the features of this package, so it runs only without `server`.

#![cfg(not(feature = "server"))]

#[test]
fn an_implementation_of_a_spec_without_its_server_half_fails_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/server_off/*.rs");
}
