use quote::ToTokens;
use syn::{TraitItemFn, parse_quote};

use super::*;
use crate::extend::NoExt;
use crate::spec::extend::tests::{record_client, rpc_protocol};
use crate::spec::{SpecOp, SpecShape};

/// A protocol that claims the methods marked `#[op]`, and puts what it was told about the trait
/// into the route.
#[derive(Default)]
struct Marked {
    asked: usize,
}

impl ToTokens for Marked {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Marked {}

impl ParseSpecMethod for Marked {
    fn spec_context(&self, _item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        Ok(rpc_protocol())
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        let before = method.attrs.len();
        let asked = self.asked;
        let codec = &cx.default_codec;
        let docs = &cx.docs;
        let trait_ident = &cx.trait_ident;

        method.attrs.retain(|attr| !attr.path().is_ident("op"));
        self.asked += 1;

        Ok((method.attrs.len() < before).then(|| {
            SpecOp::new(record_client(), SpecShape::Unary)
                .with_route(quote!(Route(#asked, stringify!(#trait_ident #codec #(#docs)*))))
        }))
    }
}

/// A protocol whose registration constant has the name of the descriptor's.
#[derive(Default)]
struct Reserved;

impl ToTokens for Reserved {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Reserved {}

impl ParseSpecMethod for Reserved {
    fn spec_context(&self, _item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        let mut protocol = rpc_protocol();

        protocol.registration_ident = parse_quote!(SPEC);

        Ok(protocol)
    }

    fn parse_spec_method(
        &mut self,
        _method: &mut TraitItemFn,
        _cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        Ok(None)
    }
}

/// Expands `item` for [`Marked`] with `args`, and returns the lowered trait.
fn expanded(args: TokenStream, item: ItemTrait) -> syn::Result<ItemTrait> {
    let args: SpecArgs<Marked> = syn::parse2(args)?;

    syn::parse2(expand(args, item, &Paths::upwell())?)
}

fn rejection(args: TokenStream, item: ItemTrait) -> String {
    match expanded(args, item) {
        Ok(_) => panic!("the spec unexpectedly expanded"),
        Err(error) => error.to_string(),
    }
}

/// The names of the methods of `item`.
fn method_names(item: &ItemTrait) -> Vec<String> {
    item.items
        .iter()
        .filter_map(|item| match item {
            TraitItem::Fn(method) => Some(method.sig.ident.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn required_and_provided_operations_get_a_bridge() {
    let item = expanded(
        quote!(),
        parse_quote! {
            trait LedgerApi {
                #[op] async fn record(&self);
                async fn local(&self);
                #[op] async fn flush(&self) {}
            }
        },
    )
    .expect("the spec expands");

    assert_eq!(
        method_names(&item),
        [
            "record",
            "local",
            "flush",
            "__upwell_call_record",
            "__upwell_call_flush"
        ]
    );
}

#[test]
fn the_errors_of_all_operations_are_reported_together() {
    let error = expanded(
        quote!(),
        parse_quote! {
            trait LedgerApi {
                #[op] async fn record(&mut self);
                #[op] async fn balance(&self);
                #[op] async fn find<T>(&self, key: T);
            }
        },
    )
    .err()
    .expect("two operations are not valid");
    let messages: Vec<String> = error.into_iter().map(|error| error.to_string()).collect();

    assert_eq!(
        messages,
        [
            "an operation must take `&self`",
            "an operation cannot have type or const parameters"
        ]
    );
}

#[test]
fn an_unclaimed_method_is_unchanged() {
    let local: TraitItemFn = parse_quote! {
        async fn local(&mut self, (a, b): (u8, u8)) -> u8 { a + b }
    };
    let item = expanded(quote!(), parse_quote!(trait LedgerApi { #local })).expect("it expands");

    let unchanged = item
        .items
        .iter()
        .any(|item| item.to_token_stream().to_string() == local.to_token_stream().to_string());

    assert!(unchanged);
}

#[test]
fn the_protocol_sees_the_trait_and_each_method_once() {
    let item = expanded(
        quote!(default_codec = codecs::Json),
        parse_quote! {
            #[doc = " A ledger."]
            #[allow(unused)]
            trait LedgerApi { async fn local(&self); #[op] async fn record(&self); }
        },
    )
    .expect("the spec expands");
    let text = item.to_token_stream().to_string();
    let route = quote!(Route(
        1usize,
        stringify!(LedgerApi codecs::Json #[doc = " A ledger."])
    ));

    assert!(text.contains(&route.to_string()), "{text}");
}

#[test]
fn the_id_defaults_to_the_trait_name_in_snake_case() {
    let item: ItemTrait = parse_quote!(
        trait LedgerApi {}
    );
    let named = |args| {
        expanded(args, item.clone())
            .expect("the spec expands")
            .to_token_stream()
            .to_string()
    };

    assert!(named(quote!()).contains("\"ledger_api\""));
    assert!(named(quote!(id = "ledger")).contains("\"ledger\""));
}

#[test]
fn the_default_id_of_a_raw_trait_name_has_no_raw_prefix() {
    let item = expanded(
        quote!(),
        parse_quote!(
            trait r#Match {}
        ),
    )
    .expect("the spec expands");

    assert!(item.to_token_stream().to_string().contains("\"match\""));
}

#[test]
fn a_registration_named_like_the_descriptor_is_rejected() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let error = expand(SpecArgs::<Reserved>::default(), item, &Paths::upwell())
        .expect_err("the name is taken");

    assert_eq!(
        error.to_string(),
        "`SPEC` is reserved for the spec's descriptor"
    );
}

#[test]
fn a_generic_trait_is_rejected() {
    assert_eq!(
        rejection(
            quote!(),
            parse_quote!(
                trait LedgerApi<T> {}
            )
        ),
        "a spec trait cannot be generic"
    );
}

#[test]
fn a_spec_without_a_protocol_does_not_expand() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let error = expand(SpecArgs::<NoExt>::default(), item, &Paths::upwell())
        .expect_err("there is no protocol");

    assert_eq!(error.to_string(), "`#[spec]` needs a protocol");
}

#[test]
fn extends_must_name_a_supertrait() {
    let error = rejection(
        quote!(extends(HealthApi)),
        parse_quote!(
            trait AdminApi {}
        ),
    );

    assert!(error.starts_with("`HealthApi` is not a supertrait of `AdminApi`"));
}
