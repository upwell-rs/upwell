use super::*;

/// A protocol without attributes.
#[derive(Clone, Debug, PartialEq)]
struct Plain;

impl Protocol for Plain {
    type Service = ();
    type Operation = ();
    type Input = ();
    type Output = ();
    type Error = ();

    const NAME: &'static str = "plain";
    const VERSION: semver::Version = semver::Version::new(1, 0, 0);
}

fn outside_method(ty: Type) -> String {
    let paths = Paths::upwell();
    let self_ty = parse_quote!(shop::Orders);
    let ty = ContractRecord::<Plain>::new(&paths, &self_ty, "Orders", ()).outside_method(&ty);

    quote!(#ty).to_string()
}

fn tokens(ty: Type) -> String {
    quote!(#ty).to_string()
}

#[test]
fn a_type_can_stand_outside_its_block() {
    let cases: [(Type, Type); 5] = [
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
            parse_quote!(Cow<'static, &'static [&'static str]>),
        ),
    ];

    for (written, expected) in cases {
        assert_eq!(outside_method(written), tokens(expected));
    }
}
