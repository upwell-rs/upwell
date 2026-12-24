use quote::ToTokens as _;
use syn::parse_quote;

use super::*;
use crate::extend::NoExt;
use crate::spec::extend::tests::{claimed, ledger_context};

#[test]
fn every_shape_maps_to_the_variant_of_its_name() {
    for shape in [
        SpecShape::Unary,
        SpecShape::ServerStreaming,
        SpecShape::ClientStreaming,
        SpecShape::Bidi,
        SpecShape::Message,
    ] {
        let path = shape_path(shape, &Paths::upwell())
            .to_token_stream()
            .to_string()
            .replace(' ', "");

        assert_eq!(path, format!("::upwell::spec::Shape::{shape:?}"));
    }
}

#[test]
fn the_identity_defaults_to_the_trait_name() {
    let item = parse_quote!(
        trait r#LedgerApi {}
    );
    let identity = SpecIdentity::from_args(&mut SpecArgs::<NoExt>::default(), &item);

    assert_eq!(identity.id.value(), "ledger_api");
    assert_eq!(identity.version.value(), "1");
    assert_eq!(identity.name.value(), "LedgerApi");
    assert!(identity.extends.is_empty());
}

#[test]
fn the_identity_keeps_the_arguments() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let mut args: SpecArgs = parse_quote!(
        id = "ledger",
        version = "2",
        name = "Ledger",
        extends(HealthApi)
    );
    let identity = SpecIdentity::from_args(&mut args, &item);

    assert_eq!(identity.id.value(), "ledger");
    assert_eq!(identity.version.value(), "2");
    assert_eq!(identity.name.value(), "Ledger");
    assert_eq!(identity.extends.len(), 1);
}

#[test]
fn the_descriptor_records_the_operations_and_the_extended_specs() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let mut args: SpecArgs = parse_quote!(extends(health::HealthApi, Probe));
    let identity = SpecIdentity::from_args(&mut args, &item);
    let ops = [
        claimed(
            parse_quote!(
                async fn r#move(&self);
            ),
            |op| op,
        ),
        claimed(
            parse_quote!(
                #[cfg(unix)]
                async fn watch(&self);
            ),
            |mut op| {
                op.shape = SpecShape::ServerStreaming;
                op
            },
        ),
    ];

    assert_eq!(
        descriptor(&identity, &ops, &ledger_context()).to_string(),
        quote! {
            ::upwell::spec::SpecDescriptor::new("ledger_api")
                .version("1")
                .name("LedgerApi")
                .protocol("rpc")
                .defined_in(
                    ::core::env!("CARGO_PKG_NAME"),
                    ::core::env!("CARGO_PKG_VERSION"),
                )
                .ops(&[
                    ::upwell::spec::OpDescriptor::new("move", ::upwell::spec::Shape::Unary),
                    #[cfg(unix)]
                    ::upwell::spec::OpDescriptor::new(
                        "watch",
                        ::upwell::spec::Shape::ServerStreaming
                    )
                ])
                .extends(&[health::HealthApi, Probe])
        }
        .to_string()
    );
}
