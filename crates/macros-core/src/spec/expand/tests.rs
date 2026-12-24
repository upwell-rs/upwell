use quote::ToTokens;
use syn::parse::ParseStream;
use syn::{TraitItemFn, parse_quote};

use super::*;
use crate::attr::parse_value;
use crate::extend::NoExt;
use crate::spec::extend::tests::{record_client, rpc_protocol, unit_types};
use crate::spec::{SpecOp, SpecProtocol, SpecShape};

/// A protocol that claims the methods marked `#[op]`, and puts what it was told about the trait
/// into the route. The codec is an argument of its own.
#[derive(Default)]
struct Marked {
    asked: usize,
    codec: Option<syn::Path>,
    spec: Option<syn::Ident>,
}

impl ToTokens for Marked {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Marked {
    fn parse_keyed(&mut self, key: &syn::Ident, input: ParseStream) -> syn::Result<bool> {
        if key != "default_codec" {
            return Ok(false);
        }

        self.codec = Some(parse_value(input)?);

        Ok(true)
    }
}

impl ParseSpecMethod for Marked {
    fn spec_context(&mut self, item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        self.spec = Some(item.ident.clone());

        Ok(rpc_protocol())
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        let before = method.attrs.len();
        let asked = self.asked;
        let codec = &self.codec;
        let docs = &cx.docs;
        let spec = &self.spec;

        method.attrs.retain(|attr| !attr.path().is_ident("op"));
        self.asked += 1;

        Ok((method.attrs.len() < before).then(|| {
            SpecOp::new(SpecShape::Unary, unit_types())
                .with_client(record_client())
                .with_route(quote!(Route(#asked, stringify!(#spec #codec #(#docs)*))))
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
    fn spec_context(&mut self, _item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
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
    let file: syn::File = syn::parse2(expand(args, item, &Paths::upwell())?)?;

    file.items
        .into_iter()
        .find_map(|item| match item {
            syn::Item::Trait(item) => Some(item),
            _ => None,
        })
        .ok_or_else(|| syn::Error::new(proc_macro2::Span::call_site(), "no trait"))
}

/// Expands `item` for [`Marked`] with `args`, and returns all emitted items as text.
fn expansion(args: TokenStream, item: ItemTrait) -> String {
    let args: SpecArgs<Marked> = syn::parse2(args).expect("the arguments parse");

    expand(args, item, &Paths::upwell())
        .expect("the spec expands")
        .to_string()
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
fn the_id_is_recorded_in_the_descriptor() {
    let item: ItemTrait = parse_quote!(
        trait LedgerApi {}
    );
    let default = expansion(quote!(), item.clone());
    let named = expansion(quote!(id = "ledger"), item);

    assert!(default.contains(&quote!(new("ledger_api")).to_string()));
    assert!(named.contains(&quote!(new("ledger")).to_string()));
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

#[test]
fn an_extending_spec_reaches_the_client_it_extends() {
    let item = parse_quote!(
        trait AdminApi: health::HealthApi {}
    );
    let text = expansion(quote!(extends(health::HealthApi)), item);

    assert!(
        text.contains(
            &quote!(pub fn health_api(&self) -> health::HealthApiClient<C, &C>).to_string()
        ),
        "{text}"
    );
}

#[test]
fn the_trait_points_at_the_descriptor_of_the_named_module() {
    let item = expanded(
        quote!(ops = ledger_ops),
        parse_quote!(
            trait LedgerApi {}
        ),
    )
    .expect("the spec expands");
    let text = item.to_token_stream().to_string();

    assert!(
        text.contains(&quote!(= &ledger_ops::SPEC;).to_string()),
        "{text}"
    );
}

#[test]
fn both_halves_of_a_spec_are_gated_and_its_features_are_checked() {
    let item = parse_quote!(
        trait LedgerApi {
            #[op]
            async fn record(&self);
        }
    );
    let text = expansion(quote!(), item);

    for expected in [
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #[allow(deprecated)]
            const __UPWELL_ROUTES
        },
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #[allow(
                deprecated,
                non_snake_case,
                unused_variables,
                clippy::all,
                clippy::pedantic
            )]
            fn __upwell_call_record
        },
        quote!(#[deny(unexpected_cfgs)]),
        quote!(#[cfg(feature = "client")] #[allow(deprecated)] #[allow(dead_code)] impl<C> LedgerApiClient<C>),
        quote!(#[cfg(feature = "client")] #[allow(deprecated)] impl<C> ::upwell::spec::CallableWith<C>),
        quote!(#[doc(hidden)] const __UPWELL_SPEC),
    ] {
        assert!(text.contains(&expected.to_string()), "{expected} in {text}");
    }
}

#[test]
fn the_client_method_calls_the_shape_of_the_operation() {
    let shapes = [
        (SpecShape::Unary, None),
        (SpecShape::Message, None),
        (
            SpecShape::Bidi,
            Some(
                "the operation `record` has the shape `Bidi`, but its client method calls `Unary`",
            ),
        ),
    ];

    for (shape, expected) in shapes {
        let called = SpecOp::new(shape, unit_types()).with_client(record_client());
        let uncalled = SpecOp::new(shape, unit_types());
        let ident = parse_quote!(record);
        let error = check_client_shape(&ident, &called).err();

        assert_eq!(
            error.map(|error| error.to_string()).as_deref(),
            expected,
            "{shape:?}"
        );
        assert!(check_client_shape(&ident, &uncalled).is_ok());
    }
}
