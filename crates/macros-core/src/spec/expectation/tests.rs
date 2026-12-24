use quote::{ToTokens as _, quote};
use syn::parse_quote;

use super::*;

/// The tokens of the first parameter of `sig` once its expectations are divided, and of the
/// attributes of its binding.
fn divided(mut sig: Signature) -> (String, String) {
    let Some(FnArg::Typed(arg)) = sig.inputs.first() else {
        panic!("the function has a parameter");
    };
    let binding = binding_attrs(&arg.attrs);

    strip_moved(&mut sig);

    (
        sig.inputs.to_token_stream().to_string(),
        quote!(#(#binding)*).to_string(),
    )
}

#[test]
fn an_unused_parameter_is_expected_at_its_binding() {
    let (parameter, binding) = divided(parse_quote!(fn f(#[expect(unused_variables)] a: u8)));

    assert_eq!(parameter, quote!(a: u8).to_string());
    assert_eq!(binding, quote!(#[expect(unused_variables)]).to_string());
}

#[test]
fn another_lint_is_expected_at_the_parameter_and_allowed_at_its_binding() {
    let (parameter, binding) = divided(parse_quote!(fn f(#[expect(clippy::ptr_arg)] a: u8)));

    assert_eq!(
        parameter,
        quote!(#[expect(clippy::ptr_arg)] a: u8).to_string()
    );
    assert_eq!(binding, quote!(#[allow(clippy::ptr_arg)]).to_string());
}

#[test]
fn the_lints_of_one_expectation_are_divided_and_keep_its_reason() {
    let (parameter, binding) = divided(parse_quote!(
        fn f(#[expect(unused, non_snake_case, reason = "r")] a: u8)
    ));

    assert_eq!(
        parameter,
        quote!(#[expect(non_snake_case, reason = "r")] a: u8).to_string()
    );
    assert_eq!(
        binding,
        quote!(#[expect(unused, reason = "r")] #[allow(non_snake_case, reason = "r")]).to_string()
    );
}

#[test]
fn another_attribute_is_kept_and_repeated() {
    let (parameter, binding) = divided(parse_quote!(fn f(#[deny(unused_variables)] a: u8)));

    assert_eq!(
        parameter,
        quote!(#[deny(unused_variables)] a: u8).to_string()
    );
    assert_eq!(binding, quote!(#[deny(unused_variables)]).to_string());
}
