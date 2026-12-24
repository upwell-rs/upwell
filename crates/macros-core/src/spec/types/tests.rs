use quote::quote;

use super::*;

#[test]
fn an_owned_type_becomes_an_associated_type() {
    for ty in [
        quote!(()),
        quote!((RecordTx, &'static str)),
        quote!(Cow<'static, [u8]>),
    ] {
        let item = associated_type("Input", &ty).expect("the type is owned");

        assert_eq!(item.to_string(), quote!(type Input = #ty;).to_string());
    }
}

#[test]
fn a_borrowing_type_is_rejected() {
    for ty in [
        quote!((&str,)),
        quote!(&'a str),
        quote!(&'_ str),
        quote!(Cow<'a, str>),
        quote!(Vec<Option<&u8>>),
        quote!(Box<dyn Display + 'a>),
    ] {
        let error = associated_type("Input", &ty).expect_err("the type borrows");

        assert_eq!(error.to_string(), BORROWED_TYPE);
    }
}

#[test]
fn tokens_that_are_no_type_are_rejected() {
    assert!(associated_type("Input", &quote!(let)).is_err());
}
