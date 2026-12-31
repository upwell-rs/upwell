//! Compile-fail coverage for every invalid macro form: each case under `tests/ui/<suite>`
//! documents its diagnostic in a `.stderr` snapshot.

#[test]
fn invalid_when_conditions_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/when/*.rs");
}

#[test]
fn invalid_contract_folders_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/finish/*.rs");
}

#[test]
fn invalid_transition_recipes_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/recipes/*.rs");
}

#[test]
fn invalid_entries_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/entries/*.rs");
}

#[test]
fn eager_components_outside_scopes_below_the_root_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/construction/*.rs");
}

#[test]
fn invalid_scope_declarations_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/scopes/*.rs");
}

#[test]
fn unsupported_attributes_on_context_accessors_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/access/*.rs");
}

#[cfg(feature = "rayon")]
#[test]
fn nested_parallel_adapters_after_current_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/rayon/*.rs");
}

#[test]
fn end_hooks_of_a_type_that_is_not_a_scope_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/end_hooks/*.rs");
}

#[test]
fn invalid_scope_lists_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/scope_lists/*.rs");
}

#[test]
fn invalid_contexts_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/context/*.rs");
}

#[test]
fn specs_in_a_crate_without_the_spec_features_fail_to_compile() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/spec_features/*.rs");
}
