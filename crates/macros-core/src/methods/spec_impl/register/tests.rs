use quote::quote;
use syn::{Item, parse_quote};

use super::*;
use crate::extend::{ParseItem, ParseKeyed, ParseMethod};
use crate::methods::spec_impl::expand::tests::{Rpcs, expansion, ledger};
use crate::methods::{MethodArgs, ParseSpecImpl, SpecImplProtocol};

/// A protocol whose registration is no item.
#[derive(Default)]
struct Malformed;

impl ToTokens for Malformed {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Malformed {}

impl ParseItem<ItemImpl> for Malformed {}

impl ParseMethod for Malformed {}

impl ParseSpecImpl for Malformed {
    fn spec_impl(&mut self, _item: &ItemImpl, _paths: &Paths) -> syn::Result<SpecImplProtocol> {
        Ok(SpecImplProtocol::new(
            parse_quote!("rpc"),
            parse_quote!(RpcCall),
            quote!(1 + 1),
        ))
    }
}

#[test]
fn the_registration_has_the_address_the_protocol_gives() {
    let spec = parse_quote!(specs::LedgerApi);
    let address = parse_quote!(super::USERS);
    let items = items(
        &spec,
        &ledger(),
        &[],
        &parse_quote!("rpc"),
        Some(&address),
        quote!(register!(ROUTES);),
        &Paths::upwell(),
    )
    .expect("the block is registered")
    .to_string();
    let expected = quote! {
        const __UPWELL_ADDRESS: &'static str = super::USERS;

        const _: () = {
            register!(ROUTES);
        };
    };

    assert!(items.contains(&expected.to_string()), "{items}");
}

#[test]
fn the_registration_repeats_the_conditions_of_the_block_and_allows_a_deprecated_spec() {
    let mut item = ledger();

    item.attrs.push(parse_quote!(#[cfg(unix)]));

    let expanded = expansion(MethodArgs::<Rpcs>::default(), item);
    let file: syn::File = syn::parse2(expanded).expect("the expansion is a sequence of items");
    let Some(Item::Const(registration)) = file.items.last() else {
        panic!("the registration is one constant");
    };
    let conditions: Vec<String> = registration
        .attrs
        .iter()
        .map(|attr| attr.to_token_stream().to_string())
        .collect();
    let expected = [
        quote!(#[cfg(not(target_family = "wasm"))]),
        quote!(#[cfg(unix)]),
        quote!(#[allow(deprecated)]),
    ]
    .map(|it| it.to_string());

    assert_eq!(conditions, expected);
}

#[test]
fn a_registration_that_is_no_item_is_an_error() {
    let expanded = expansion(MethodArgs::<Malformed>::default(), ledger());

    assert!(expanded.to_string().contains("compile_error"));
}
