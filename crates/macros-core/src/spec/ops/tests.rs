use proc_macro2::TokenStream;
use quote::ToTokens as _;
use syn::{Item, ItemMod, Visibility, parse_quote};

use super::*;
use crate::extend::NoExt;
use crate::spec::SpecArgs;
use crate::spec::extend::tests::{claimed, ledger_context, ledger_types};

/// The items emitted beside `item`, whose operations are `ops`, parsed.
fn emitted(item: ItemTrait, ops: &[ClaimedOp]) -> syn::Result<syn::File> {
    let identity = SpecIdentity::from_args(&mut SpecArgs::<NoExt>::default(), &item);
    let cx = ledger_context();
    let names = ModuleNames::new(&item, ops, &cx)?;
    let tokens = items(&item, &names, &identity, ops, &cx)?;

    syn::parse2(tokens)
}

/// The module among the items of `file`.
fn module_of(file: &syn::File) -> &ItemMod {
    file.items
        .iter()
        .find_map(|item| match item {
            Item::Mod(module) => Some(module),
            _ => None,
        })
        .expect("there is a module")
}

/// The structs of the module of `file`, as text.
fn structs_of(file: &syn::File) -> Vec<String> {
    module_of(file)
        .content
        .iter()
        .flat_map(|(_, items)| items)
        .filter_map(|item| match item {
            Item::Struct(marker) => Some(marker.to_token_stream().to_string()),
            _ => None,
        })
        .collect()
}

/// The one impl among the items of `file` of a trait whose name is `name`.
fn impl_of<'a>(file: &'a syn::File, name: &str) -> &'a ItemImpl {
    let found: Vec<_> = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Impl(item) => Some(item),
            _ => None,
        })
        .filter(|item| {
            item.trait_
                .as_ref()
                .and_then(|(_, path, _)| path.segments.last())
                .is_some_and(|last| last.ident == name)
        })
        .collect();
    let [only] = found[..] else {
        panic!("there is one impl of `{name}`");
    };

    only
}

/// Whether the header and the first items of `item` are those of `expected`.
fn starts_as(item: &ItemImpl, expected: TokenStream) -> bool {
    let expected: ItemImpl = syn::parse2(expected).expect("an impl is expected");
    let expected = expected.to_token_stream().to_string();
    let start = expected
        .strip_suffix('}')
        .expect("an impl ends with a brace");

    item.to_token_stream().to_string().starts_with(start)
}

#[test]
fn every_operation_has_a_documented_marker() {
    let ops = [
        claimed(
            parse_quote!(
                #[doc = " Records."]
                async fn record_tx(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                async fn flush(&self) {}
            ),
            |op| op,
        ),
    ];
    let file = emitted(
        parse_quote!(
            pub trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");

    assert_eq!(module_of(&file).ident, "ledger_api");
    assert_eq!(
        structs_of(&file),
        [
            quote!(
                #[doc = " The `record_tx` operation of `LedgerApi`."]
                #[derive(
                    ::core::clone::Clone,
                    ::core::marker::Copy,
                    ::core::fmt::Debug,
                    ::core::default::Default,
                )]
                #[allow(dead_code)]
                pub struct RecordTx;
            )
            .to_string(),
            quote!(
                #[doc = " The `flush` operation of `LedgerApi`."]
                #[derive(
                    ::core::clone::Clone,
                    ::core::marker::Copy,
                    ::core::fmt::Debug,
                    ::core::default::Default,
                )]
                #[allow(dead_code)]
                pub struct Flush;
            )
            .to_string(),
            quote!(
                #[doc = " Stands for the spec: its descriptor is written on it, and it is the instance of the"]
                #[doc = " client that calls the spec's own address."]
                #[doc(hidden)]
                pub struct __UpwellSpec;
            )
            .to_string(),
        ]
    );
}

#[test]
fn the_module_reads_the_descriptor_through_a_trait_implemented_beside_it() {
    let file = emitted(
        parse_quote!(
            #[cfg(test)]
            trait LedgerApi {}
        ),
        &[],
    )
    .expect("the module is emitted");
    let module = quote! {
        #[cfg(test)]
        #[doc = " The operations of the spec `LedgerApi`."]
        mod ledger_api {
            #[doc = " Stands for the spec: its descriptor is written on it, and it is the instance of the"]
            #[doc = " client that calls the spec's own address."]
            #[doc(hidden)]
            pub(super) struct __UpwellSpec;

            #[doc = " Gives the module the descriptor, which is written beside the trait."]
            #[doc(hidden)]
            pub(super) trait __UpwellDescribed {
                type Ty;

                const VALUE: Self::Ty;
            }

            #[doc = " The descriptor of the spec, a `SpecDescriptor`."]
            #[allow(dead_code)]
            pub(super) const SPEC: <__UpwellSpec as __UpwellDescribed>::Ty =
                <__UpwellSpec as __UpwellDescribed>::VALUE;
        }
    };
    let implementation = quote! {
        #[cfg(test)]
        impl ledger_api::__UpwellDescribed for ledger_api::__UpwellSpec {
            type Ty = ::upwell::spec::SpecDescriptor;
        }
    };

    assert_eq!(
        module_of(&file).to_token_stream().to_string(),
        module.to_string()
    );
    assert!(starts_as(
        impl_of(&file, "__UpwellDescribed"),
        implementation
    ));
}

#[test]
fn a_marker_implements_operation_with_the_protocols_types() {
    let ops = [claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |mut op| {
            op.types = ledger_types();
            op
        },
    )];
    let file = emitted(
        parse_quote!(
            trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");
    let operation = impl_of(&file, "Operation");

    assert_eq!(
        operation.to_token_stream().to_string(),
        quote! {
            impl ::upwell::spec::Operation for ledger_api::Record {
                const NAME: &'static str = "record";
                const SHAPE: ::upwell::spec::Shape = ::upwell::spec::Shape::Unary;
                const SPEC: &'static ::upwell::spec::SpecDescriptor = &ledger_api::SPEC;
                type Input = RecordTx;
                type Output = Recorded;
                type Error = LedgerError;
            }
        }
        .to_string()
    );
}

#[test]
fn the_protocols_impls_share_a_block_with_the_conditions() {
    let ops = [claimed(
        parse_quote!(
            #[cfg(unix)]
            async fn record(&self);
        ),
        |op| {
            op.with_op_impls(
                quote!(impl ledger_api::Record {} impl Marked for ledger_api::Record {}),
            )
        },
    )];
    let file = emitted(
        parse_quote!(
            #[cfg(test)]
            trait LedgerApi {}
        ),
        &ops,
    )
    .expect("the module is emitted");
    let block = quote! {
        #[cfg(test)]
        #[cfg(unix)]
        const _: () = {
            impl ledger_api::Record {}
            impl Marked for ledger_api::Record {}
        };
    };
    let text = file.to_token_stream().to_string();

    assert!(text.contains(&block.to_string()), "{text}");
}

#[test]
fn the_hidden_constant_and_the_module_follow_the_traits_visibility() {
    let file = emitted(
        parse_quote!(
            pub(crate) trait LedgerApi {}
        ),
        &[],
    )
    .expect("the module is emitted");
    let constant = quote! {
        #[doc(hidden)]
        #[allow(non_upper_case_globals, dead_code)]
        pub(crate) const LedgerApi: &'static ::upwell::spec::SpecDescriptor = &ledger_api::SPEC;
    };

    assert!(matches!(module_of(&file).vis, Visibility::Restricted(_)));
    assert!(
        file.to_token_stream()
            .to_string()
            .ends_with(&constant.to_string())
    );
}

#[test]
fn protocol_impls_that_do_not_parse_are_an_error() {
    let ops = [claimed(
        parse_quote!(
            async fn record(&self);
        ),
        |op| op.with_op_impls(quote!(let)),
    )];
    let result = emitted(
        parse_quote!(
            trait LedgerApi {}
        ),
        &ops,
    );

    assert!(result.is_err());
}
