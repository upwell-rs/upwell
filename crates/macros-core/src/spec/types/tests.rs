use quote::quote;
use syn::parse_quote;

use super::*;

#[test]
fn an_owned_type_becomes_an_associated_type() {
    let types: [Type; 3] = [
        parse_quote!(()),
        parse_quote!((RecordTx, &'static str)),
        parse_quote!(Cow<'static, [u8]>),
    ];

    for ty in types {
        let item = associated_type("Input", &ty).expect("the type is owned");

        assert_eq!(item.to_string(), quote!(type Input = #ty;).to_string());
    }
}

#[test]
fn a_borrowing_type_is_rejected() {
    let types: [Type; 6] = [
        parse_quote!((&str,)),
        parse_quote!(&'a str),
        parse_quote!(&'_ str),
        parse_quote!(Cow<'a, str>),
        parse_quote!(Vec<Option<&u8>>),
        parse_quote!(Box<dyn Display + 'a>),
    ];

    for ty in types {
        let error = associated_type("Input", &ty).expect_err("the type borrows");

        assert_eq!(error.to_string(), BORROWED_TYPE);
    }
}
