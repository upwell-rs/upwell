use super::*;

use syn::parse_quote;

/// The type outside `block`, or nothing if it cannot be named there.
fn outside_block(block: &ItemImpl, mut ty: Type) -> Option<String> {
    let method = parse_quote!(<const SIZE: usize>);
    let mut outside = OutsideMethod::new(block, &method);

    outside.visit_type_mut(&mut ty);

    (!outside.is_unnameable).then(|| tokens(ty))
}

fn outside_method(ty: Type) -> Option<String> {
    outside_block(
        &parse_quote!(
            impl<'a> shop::Orders {}
        ),
        ty,
    )
}

fn tokens(ty: Type) -> String {
    quote!(#ty).to_string()
}

#[test]
fn a_type_can_stand_outside_its_block() {
    let cases: [(Type, Type); 9] = [
        (parse_quote!(Vec<Order>), parse_quote!(Vec<Order>)),
        (
            parse_quote!(Result<Self, u8>),
            parse_quote!(Result<shop::Orders, u8>),
        ),
        (
            parse_quote!([u8; Self::SIZE]),
            parse_quote!([u8; <shop::Orders>::SIZE]),
        ),
        (
            parse_quote!(Page<{ Self::SIZE }>),
            parse_quote!(Page<{ <shop::Orders>::SIZE }>),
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
        assert_eq!(outside_method(written), Some(tokens(expected)));
    }
}

#[test]
fn a_type_of_a_trait_is_named_through_it() {
    let block = parse_quote!(impl shop::Failure<u8> for Orders {});

    assert_eq!(
        outside_block(&block, parse_quote!(Option<Self::Body>)),
        Some(tokens(parse_quote!(
            Option<<Orders as shop::Failure<u8>>::Body>
        )))
    );
}

#[test]
fn a_type_that_needs_its_method_has_no_name() {
    let block: ItemImpl = parse_quote!(
        impl<T> Orders<T> {}
    );
    let types: [Type; 6] = [
        parse_quote!(Vec<impl Stream<Item = u8>>),
        parse_quote!(Page<T>),
        parse_quote!(T::Body),
        parse_quote!(Option<Self>),
        parse_quote!([u8; SIZE]),
        parse_quote!(Page<{ SIZE + 1 }>),
    ];

    for ty in types {
        let text = type_text(&ty);

        assert_eq!(outside_block(&block, ty), None, "for `{text}`");
    }

    assert!(outside_block(&block, parse_quote!(shop::T)).is_some());
}

#[test]
fn only_conditions_are_copied() {
    let method: ImplItemFn = parse_quote! {
        #[doc = "Reads."]
        #[cfg(unix)]
        #[cfg_attr(not(bulk), cfg(any()), inline)]
        #[cfg_attr(bulk, inline)]
        #[cfg_attr(all(a, b), cfg_attr(c, inline, cfg(d)))]
        fn read() {}
    };
    let conditions: Vec<_> = method
        .attrs
        .iter()
        .filter_map(condition)
        .map(|condition| condition.to_string())
        .collect();

    assert_eq!(
        conditions,
        [
            quote!(cfg(unix)),
            quote!(cfg_attr(not(bulk), cfg(any()))),
            quote!(cfg_attr(all(a, b), cfg_attr(c, cfg(d)))),
        ]
        .map(|condition| condition.to_string())
    );
}
