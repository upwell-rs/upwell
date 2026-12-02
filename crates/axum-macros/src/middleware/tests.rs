use syn::parse_quote;

use super::*;

fn paths() -> Paths {
    Paths::new(parse_quote!(::core_crate), parse_quote!(::plugin_crate))
}

#[test]
fn descriptors_describe_each_middleware_in_declaration_order() {
    let middleware: Vec<Path> = vec![parse_quote!(Audit), parse_quote!(auth::Gate)];

    let tokens = descriptors(&middleware, &paths());

    assert_eq!(
        tokens.to_string(),
        quote!(&[
            ::core_crate::TypeDescriptor::of::<Audit>("Audit"),
            ::core_crate::TypeDescriptor::of::<auth::Gate>("auth :: Gate")
        ])
        .to_string()
    );
}

#[test]
fn no_middleware_is_an_empty_slice() {
    let tokens = descriptors(&[], &paths());

    assert_eq!(tokens.to_string(), quote!(&[]).to_string());
}
