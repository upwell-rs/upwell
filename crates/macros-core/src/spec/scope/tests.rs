use quote::ToTokens as _;

use super::*;

#[test]
fn inner_visibility_reaches_as_far_as_the_traits() {
    let cases: [(Visibility, Visibility); 7] = [
        (parse_quote!(pub), parse_quote!(pub)),
        (parse_quote!(pub(crate)), parse_quote!(pub(crate))),
        (
            parse_quote!(pub(in crate::a)),
            parse_quote!(pub(in crate::a)),
        ),
        (Visibility::Inherited, parse_quote!(pub(super))),
        (parse_quote!(pub(self)), parse_quote!(pub(super))),
        (parse_quote!(pub(super)), parse_quote!(pub(in super::super))),
        (
            parse_quote!(pub(in super::x)),
            parse_quote!(pub(in super::super::x)),
        ),
    ];

    for (beside, inside) in cases {
        assert_eq!(
            inner_visibility(&beside).to_token_stream().to_string(),
            inside.to_token_stream().to_string()
        );
    }
}

#[test]
fn a_relative_path_is_rewritten_for_an_inner_module() {
    let cases: [(Path, Path); 5] = [
        (parse_quote!(::upwell), parse_quote!(::upwell)),
        (parse_quote!(crate::a), parse_quote!(crate::a)),
        (parse_quote!(self::a), parse_quote!(super::a)),
        (parse_quote!(super::a), parse_quote!(super::super::a)),
        (parse_quote!(a::b), parse_quote!(a::b)),
    ];

    for (beside, inside) in cases {
        assert_eq!(
            from_inner_module(&beside).to_token_stream().to_string(),
            inside.to_token_stream().to_string()
        );
    }
}
