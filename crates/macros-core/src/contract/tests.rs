use super::*;

use syn::parse_quote;

/// The type outside `impl shop::Orders`, and whether it has an `impl Trait`.
fn outside_method(mut ty: Type) -> (String, bool) {
    let self_ty = parse_quote!(shop::Orders);
    let mut outside = OutsideMethod::new(&self_ty);

    outside.visit_type_mut(&mut ty);

    (tokens(ty), outside.is_opaque)
}

fn tokens(ty: Type) -> String {
    quote!(#ty).to_string()
}

#[test]
fn a_type_can_stand_outside_its_block() {
    let cases: [(Type, Type); 7] = [
        (parse_quote!(Vec<Order>), parse_quote!(Vec<Order>)),
        (
            parse_quote!(Result<Self, u8>),
            parse_quote!(Result<shop::Orders, u8>),
        ),
        (parse_quote!(Self::Body), parse_quote!(<shop::Orders>::Body)),
        (
            parse_quote!(<Self as Failure>::Body),
            parse_quote!(<shop::Orders as Failure>::Body),
        ),
        (
            parse_quote!(Cow<'a, &'_ [&str]>),
            parse_quote!(Cow<'static, &'_ [&str]>),
        ),
        (
            parse_quote!(for<'b> fn(&'b str, &'a str)),
            parse_quote!(for<'b> fn(&'b str, &'static str)),
        ),
        (
            parse_quote!((Box<dyn for<'b> Fn(&'b str)>, &'b str)),
            parse_quote!((Box<dyn for<'b> Fn(&'b str)>, &'static str)),
        ),
    ];

    for (written, expected) in cases {
        assert_eq!(outside_method(written), (tokens(expected), false));
    }
}

#[test]
fn an_opaque_type_is_noticed() {
    assert!(outside_method(parse_quote!(Vec<impl Stream<Item = Self>>)).1);
}
