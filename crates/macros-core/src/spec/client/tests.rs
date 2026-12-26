use proc_macro2::Span;
use quote::ToTokens;
use syn::{ItemImpl, TraitItemFn, parse_quote};

use super::*;
use crate::paths::Paths;
use crate::spec::extend::tests::{claimed, ledger_context, record_client, rpc_protocol};
use crate::spec::{SpecOp, SpecProtocol};

/// A protocol that adds the items it holds to the client.
#[derive(Default)]
struct Extra(TokenStream);

impl ParseSpecMethod for Extra {
    fn spec_context(&mut self, _item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        Ok(rpc_protocol())
    }

    fn parse_spec_method(
        &mut self,
        _method: &mut TraitItemFn,
        _cx: &SpecContext,
    ) -> syn::Result<Option<SpecOp>> {
        Ok(None)
    }

    fn extra_client_tokens(
        &self,
        cx: &SpecContext,
        client_ident: &Ident,
        methods: &[ClientMethod],
    ) -> TokenStream {
        let extra = &self.0;
        let attrs = methods.iter().flat_map(|method| &method.attrs);

        if extra.is_empty() {
            return TokenStream::new();
        }

        let marker = cx.paths.core("Browser");

        quote!(#(#attrs)* impl #client_ident<#marker> {} #extra)
    }
}

/// The client items of `item`, which extends `extends`, with the operations `ops` and the
/// protocol's `extra` items.
fn emitted(
    item: ItemTrait,
    extends: &[Path],
    ops: &[ClaimedOp],
    extra: TokenStream,
    cx: &SpecContext,
) -> syn::Result<TokenStream> {
    let names = ModuleNames::new(&item, ops, cx)?;

    items(&item, &names, extends, ops, &Extra(extra), cx)
}

/// The client items of an empty `pub trait LedgerApi` with the operations `ops`, as text.
fn ledger_client(ops: &[ClaimedOp], extra: TokenStream) -> syn::Result<String> {
    let item = parse_quote!(
        pub trait LedgerApi {}
    );

    emitted(item, &[], ops, extra, &ledger_context()).map(|tokens| tokens.to_string())
}

/// An operation `record` with docs and a condition.
fn conditional_record() -> ClaimedOp {
    claimed(
        parse_quote!(
            #[doc = " Records."]
            #[cfg(unix)]
            async fn record(&self);
        ),
        |op| op,
    )
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

#[test]
fn a_client_wraps_a_transport_and_has_the_docs_of_the_trait() {
    let cx = ledger_context().with_docs(vec![parse_quote!(#[doc = " A ledger."])]);
    let item = parse_quote!(
        #[cfg(test)]
        pub(crate) trait LedgerApi {}
    );
    let client = emitted(item, &[], &[], quote!(), &cx).expect("the client is emitted");
    let expected: syn::File = parse_quote! {
        #[cfg(test)]
        #[cfg(feature = "client")]
        #[doc = " The client of the spec `LedgerApi`, over the transport `C`."]
        #[doc = ""]
        #[doc = " A ledger."]
        #[allow(dead_code)]
        pub(crate) struct LedgerApiClient<C, __UpwellHolder = C>(
            __UpwellHolder,
            ::core::marker::PhantomData<fn() -> C>
        );

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(dead_code)]
        impl<C> LedgerApiClient<C> {
            #[doc = " A client that calls the operations over `transport`."]
            pub fn new(transport: C) -> Self {
                Self::__upwell_over(transport)
            }
        }

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(dead_code)]
        impl<C, __UpwellHolder: ::core::borrow::Borrow<C>> LedgerApiClient<C, __UpwellHolder> {
            #[doc(hidden)]
            pub fn __upwell_over(holder: __UpwellHolder) -> Self {
                Self(holder, ::core::marker::PhantomData)
            }

            #[doc = " The transport the operations are called over."]
            pub fn transport(&self) -> &C {
                <__UpwellHolder as ::core::borrow::Borrow<C>>::borrow(&self.0)
            }
        }
    };

    assert_eq!(client.to_string(), text(&expected));
}

#[test]
fn the_methods_come_from_the_shared_assembly_with_the_operations_attributes() {
    let method = ClientMethod {
        attrs: vec![quote!(#[doc = " Records."]), quote!(#[cfg(unix)])],
        ..record_client()
    };
    let method_impl: ItemImpl = client_methods(
        &parse_quote!(LedgerApiClient),
        &[method],
        ClientForm::Holder,
        &Paths::upwell(),
    )
    .and_then(|method_impl| syn::parse2(method_impl).ok())
    .expect("there is a block of methods");
    let client = ledger_client(&[conditional_record()], quote!()).expect("the client is emitted");
    let expected = text(&quote! {
        #[cfg(feature = "client")]
        #[allow(dead_code)]
        #method_impl
    });

    assert!(client.contains(&expected), "{client}");
}

#[test]
fn the_accessors_of_the_extended_specs_are_gated() {
    let extends: [Path; 1] = [parse_quote!(health::HealthApi)];
    let item = parse_quote!(
        trait LedgerApi: health::HealthApi {}
    );
    let client = emitted(item, &extends, &[], quote!(), &ledger_context())
        .expect("the client is emitted")
        .to_string();
    let accessors: syn::File = ClientSurface::new(&extends)
        .expect("the path names an accessor")
        .accessor_impls(&parse_quote!(LedgerApiClient))
        .and_then(|accessors| syn::parse2(accessors).ok())
        .expect("there are blocks of accessors");
    let blocks = accessors.items;
    let expected = quote!(#(#[cfg(feature = "client")] #blocks)*).to_string();

    assert!(client.ends_with(&expected), "{client}");
}

#[test]
fn a_marker_is_callable_with_what_its_client_method_accepts() {
    let op = conditional_record();
    let bounds = client_method_bounds(&record_client(), &Paths::upwell());
    let client = ledger_client(&[op], quote!()).expect("the client is emitted");
    let expected = text(&quote! {
        #[cfg(feature = "client")]
        #[cfg(unix)]
        impl<C> ::upwell::spec::CallableWith<C> for ledger_api::Record
        where
            #bounds,
        {
        }
    });

    assert!(client.ends_with(&expected), "{client}");
}

#[test]
fn every_item_of_the_protocol_is_gated() {
    let extra = quote! {
        struct Browser;
        bindings! {}
    };
    let client = ledger_client(&[conditional_record()], extra).expect("the client is emitted");
    let expected = text(&quote! {
        #[cfg(feature = "client")]
        #[doc = " Records."]
        #[cfg(unix)]
        impl LedgerApiClient<::upwell::Browser> {}

        #[cfg(feature = "client")]
        struct Browser;

        #[cfg(feature = "client")]
        bindings! {}
    });

    assert!(client.contains(&expected), "{client}");
}

#[test]
fn client_tokens_of_the_protocol_that_do_not_parse_are_an_error() {
    assert!(ledger_client(&[], quote!(let)).is_err());
}

#[test]
fn an_operation_cannot_take_the_name_of_a_client_method() {
    for name in ["new", "transport", "__upwell_over"] {
        let ident = Ident::new_raw(name, Span::call_site());
        let op = claimed(
            parse_quote!(
                async fn #ident(&self);
            ),
            |op| {
                op.with_client(ClientMethod {
                    ident,
                    ..record_client()
                })
            },
        );
        let error = ledger_client(&[op], quote!()).expect_err("the name is taken");

        assert_eq!(
            error.to_string(),
            format!("the client of a spec has its own method `{name}`; rename the operation")
        );
    }
}

#[test]
fn an_operation_without_a_client_method_adds_nothing_to_the_client() {
    let op = claimed(
        parse_quote!(
            async fn transport(&self);
        ),
        |mut op| {
            op.client = None;
            op
        },
    );
    let without = ledger_client(&[], quote!()).expect("the client is emitted");
    let client = ledger_client(&[op], quote!()).expect("the name is free");

    assert_eq!(client, without);
}
