use proc_macro2::Span;
use quote::ToTokens;
use syn::{Generics, ItemImpl, TraitItemFn, parse_quote};

use super::*;
use crate::extend::NoExt;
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
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<SpecOp> {
        NoExt.parse_spec_method(method, cx)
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

/// A deprecated operation `record` with docs and a condition.
fn conditional_record() -> ClaimedOp {
    claimed(
        parse_quote!(
            #[doc = " Records."]
            #[cfg(unix)]
            #[deprecated]
            async fn record(&self);
        ),
        |op| op,
    )
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

#[test]
fn a_client_wraps_a_transport_and_is_documented_and_deprecated_as_the_trait() {
    let cx = ledger_context().with_docs(vec![parse_quote!(#[doc = " A ledger."])]);
    let item = parse_quote!(
        #[cfg(test)]
        #[deprecated]
        pub(crate) trait LedgerApi {}
    );
    let client = emitted(item, &[], &[], quote!(), &cx).expect("the client is emitted");
    let expected: syn::File = parse_quote! {
        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        #[doc = " The client of the spec `LedgerApi` for the implementation its `SpecInstance` names, which calls its operations over a transport."]
        #[doc = ""]
        #[doc = " A ledger."]
        #[deprecated]
        #[allow(dead_code)]
        pub(crate) struct LedgerApiClientAt<__UpwellInstance, __UpwellTransport, __UpwellHolder = __UpwellTransport>(
            __UpwellHolder,
            ::core::marker::PhantomData<(fn() -> __UpwellInstance, fn() -> __UpwellTransport,)>
        );

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        #[allow(dead_code)]
        impl<__UpwellInstance, __UpwellTransport>
            LedgerApiClientAt<__UpwellInstance, __UpwellTransport>
        {
            #[doc = " A client that calls the operations over `transport`."]
            pub fn new(transport: __UpwellTransport) -> Self
            where
                __UpwellInstance: ::upwell::spec::SpecInstance,
            {
                const {
                    ::upwell::spec::__private::assert_instance(
                        <__UpwellInstance as ::upwell::spec::SpecInstance>::SPEC,
                        &ledger_api::SPEC
                    )
                }
                Self(transport, ::core::marker::PhantomData)
            }
        }

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        impl<
            __UpwellInstance: ::upwell::spec::SpecInstance,
            __UpwellTransport,
            __UpwellHolder: ::core::borrow::Borrow<__UpwellTransport>
        > ::upwell::spec::SpecClient<__UpwellTransport>
            for LedgerApiClientAt<__UpwellInstance, __UpwellTransport, __UpwellHolder>
        {
            type Holder = __UpwellHolder;

            fn over(holder: __UpwellHolder) -> Self {
                const {
                    ::upwell::spec::__private::assert_instance(
                        <__UpwellInstance as ::upwell::spec::SpecInstance>::SPEC,
                        &ledger_api::SPEC
                    )
                }
                Self(holder, ::core::marker::PhantomData)
            }

            fn transport(&self) -> &__UpwellTransport {
                <__UpwellHolder as ::core::borrow::Borrow<__UpwellTransport>>::borrow(&self.0)
            }
        }

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        impl<__UpwellInstance, __UpwellTransport, __UpwellHolder: ::core::clone::Clone> ::core::clone::Clone
            for LedgerApiClientAt<__UpwellInstance, __UpwellTransport, __UpwellHolder>
        {
            fn clone(&self) -> Self {
                Self(
                    <__UpwellHolder as ::core::clone::Clone>::clone(&self.0),
                    ::core::marker::PhantomData,
                )
            }
        }

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        impl ::upwell::spec::SpecInstance for ledger_api::__UpwellSpec {
            const SPEC: &'static ::upwell::spec::SpecDescriptor = &ledger_api::SPEC;
        }

        #[cfg(test)]
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        #[doc = " The client of the spec `LedgerApi` at the spec's own address, which calls its operations over a transport."]
        #[doc = ""]
        #[doc = " A ledger."]
        #[deprecated]
        #[allow(dead_code)]
        pub(crate) type LedgerApiClient<__UpwellTransport, __UpwellHolder = __UpwellTransport> =
            LedgerApiClientAt<ledger_api::__UpwellSpec, __UpwellTransport, __UpwellHolder>;
    };

    assert_eq!(client.to_string(), text(&expected));
}

#[test]
fn the_alias_of_a_generic_spec_has_the_parameters_of_the_trait_without_their_bounds() {
    let item: ItemTrait = parse_quote!(
        pub trait LedgerApi<T: Clone, const N: usize>
        where
            T: Send,
        {
        }
    );
    let cx = ledger_context().with_generics(item.generics.clone());
    let client = emitted(item, &[], &[], quote!(), &cx)
        .expect("the client is emitted")
        .to_string();
    let expected = quote! {
        pub type LedgerApiClient<T, const N: usize, __UpwellTransport, __UpwellHolder = __UpwellTransport> =
            LedgerApiClientAt<T, N, ledger_api::__UpwellSpec, __UpwellTransport, __UpwellHolder>;
    };

    assert!(client.contains(&expected.to_string()), "{client}");
}

#[test]
fn the_methods_come_from_the_shared_assembly_with_the_operations_attributes() {
    let method = ClientMethod {
        attrs: vec![
            quote!(#[doc = " Records."]),
            quote!(#[cfg(unix)]),
            quote!(#[deprecated]),
        ],
        ..record_client()
    };
    let method_impl: ItemImpl = spec_client_impl(
        &parse_quote!(LedgerApiClientAt),
        &[method],
        &Generics::default(),
        &Paths::upwell(),
    )
    .and_then(|method_impl| syn::parse2(method_impl).ok())
    .expect("there is a block of methods");
    let client = ledger_client(&[conditional_record()], quote!()).expect("the client is emitted");
    let expected = text(&quote! {
        #[cfg(feature = "client")]
        #[allow(deprecated)]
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
        .accessor_impls(
            &parse_quote!(LedgerApiClientAt),
            &Generics::default(),
            &Paths::upwell(),
        )
        .and_then(|accessors| syn::parse2(accessors).ok())
        .expect("there are blocks of accessors");
    let blocks = accessors.items;
    let expected = quote!(#(#[cfg(feature = "client")] #[allow(deprecated)] #blocks)*).to_string();

    assert!(client.ends_with(&expected), "{client}");
}

#[test]
fn a_marker_is_callable_with_what_its_client_method_accepts() {
    let op = conditional_record();
    let bounds = client_method_bounds(&record_client(), &Paths::upwell());
    let client = ledger_client(&[op], quote!()).expect("the client is emitted");
    let expected = text(&quote! {
        #[cfg(feature = "client")]
        #[allow(deprecated)]
        #[cfg(unix)]
        impl<__UpwellTransport> ::upwell::spec::__private::Sealed<__UpwellTransport> for ledger_api::Record
        where
            #bounds,
        {
        }

        #[cfg(feature = "client")]
        #[allow(deprecated)]
        #[cfg(unix)]
        impl<__UpwellTransport> ::upwell::spec::CallableWith<__UpwellTransport> for ledger_api::Record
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
        #[allow(deprecated)]
        #[doc = " Records."]
        #[cfg(unix)]
        #[deprecated]
        impl LedgerApiClientAt<::upwell::Browser> {}

        #[cfg(feature = "client")]
        #[allow(deprecated)]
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
fn only_the_name_of_the_constructor_is_taken() {
    for (name, taken) in [("new", true), ("transport", false), ("over", false)] {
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
        let error = ledger_client(&[op], quote!())
            .err()
            .map(|error| error.to_string());

        assert_eq!(
            error,
            taken.then(|| format!(
                "the client of a spec has its own method `{name}`; rename the operation"
            ))
        );
    }
}

#[test]
fn an_operation_without_a_client_method_adds_nothing_to_the_client() {
    let op = claimed(
        parse_quote!(
            async fn new(&self);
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
