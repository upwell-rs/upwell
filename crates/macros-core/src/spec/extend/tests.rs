use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{ItemTrait, TraitItemFn, parse_quote};

use crate::client::{Capability, ClientMethod};
use crate::extend::NoExt;
use crate::paths::Paths;
use crate::spec::lower;
use crate::spec::operation::ClaimedOp;

use super::{ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape};

#[test]
fn every_capability_maps_to_its_shape() {
    for (capability, shape) in [
        (Capability::Unary, SpecShape::Unary),
        (Capability::ServerStreaming, SpecShape::ServerStreaming),
        (Capability::ClientStreaming, SpecShape::ClientStreaming),
        (Capability::BidiStreaming, SpecShape::Bidi),
    ] {
        assert_eq!(SpecShape::from(capability), shape);
    }
}

#[test]
fn a_spec_without_a_protocol_is_rejected() {
    let item: ItemTrait = syn::parse_quote!(
        trait LedgerApi {}
    );
    let error = NoExt.spec_context(&item, &Paths::upwell()).err();

    assert_eq!(
        error.map(|error| error.to_string()),
        Some("`#[spec]` needs a protocol".into())
    );
}

/// A client method whose fields are all at their simplest.
pub(in crate::spec) fn record_client() -> ClientMethod {
    ClientMethod {
        ident: parse_quote!(record),
        path: "Ledger.record".into(),
        capability: Capability::Unary,
        request: None,
        encode_as: None,
        req_item: None,
        resp_item: None,
        response: parse_quote!(()),
        error_ty: None,
        extra_args: Vec::new(),
        request_envelope: None,
        request_builder: None,
        response_envelope: None,
        response_mapper: None,
        override_bounds: None,
        override_ret: None,
        override_body: None,
        trailing_args: Vec::new(),
        attrs: Vec::new(),
    }
}

/// A protocol named `rpc` that registers a slice of `Route`s.
pub(in crate::spec) fn rpc_protocol() -> SpecProtocol {
    SpecProtocol::new(
        parse_quote!("rpc"),
        parse_quote!(Connection),
        (parse_quote!(ROUTES), parse_quote!(&[Route])),
    )
}

/// The context of the spec trait `LedgerApi` of [`rpc_protocol`].
pub(in crate::spec) fn ledger_context() -> SpecContext {
    SpecContext::new(parse_quote!(LedgerApi), Paths::upwell(), rpc_protocol())
}

/// `method`, lowered and claimed as a unary operation described by `describe`.
pub(in crate::spec) fn claimed(
    mut method: TraitItemFn,
    describe: impl FnOnce(SpecOp) -> SpecOp,
) -> ClaimedOp {
    let lowered = lower::lower_method(&mut method).expect("the method is an operation");
    let op = SpecOp::new(record_client(), SpecShape::Unary);

    ClaimedOp::new(&method, lowered, describe(op))
}

fn text(tokens: &impl ToTokens) -> String {
    tokens.to_token_stream().to_string()
}

#[test]
fn a_new_protocol_keeps_what_it_was_given() {
    let protocol = rpc_protocol();

    assert_eq!(protocol.name.value(), "rpc");
    assert_eq!(text(&protocol.call_context), text(&quote!(Connection)));
    assert_eq!(text(&protocol.registration_ident), "ROUTES");
    assert_eq!(text(&protocol.registration_ty), text(&quote!(&[Route])));
}

#[test]
fn a_new_operation_has_unit_types_and_no_bodies() {
    let op = SpecOp::new(record_client(), SpecShape::Unary);

    assert_eq!(op.client.path, "Ledger.record");
    assert_eq!(op.shape, SpecShape::Unary);
    assert_eq!(text(&op.input), text(&quote!(())));
    assert_eq!(text(&op.output), text(&quote!(())));
    assert_eq!(text(&op.error), text(&quote!(::core::convert::Infallible)));
    assert!(op.dispatch.is_empty());
    assert!(op.route.is_empty());
    assert!(op.op_impls.is_empty());
}

#[test]
fn every_operation_setter_sets_its_field() {
    let op = SpecOp::new(record_client(), SpecShape::Unary)
        .with_input(quote!(RecordTx))
        .with_output(quote!(Recorded))
        .with_error(quote!(LedgerError))
        .with_dispatch(quote!(dispatch))
        .with_route(quote!(route))
        .with_op_impls(quote!(impls));
    let fields: [&TokenStream; 6] = [
        &op.input,
        &op.output,
        &op.error,
        &op.dispatch,
        &op.route,
        &op.op_impls,
    ];

    assert_eq!(
        fields.map(ToString::to_string),
        [
            "RecordTx",
            "Recorded",
            "LedgerError",
            "dispatch",
            "route",
            "impls"
        ]
    );
}

#[test]
fn context_new_has_no_codec_and_no_docs() {
    let context = SpecContext::new(parse_quote!(LedgerApi), Paths::upwell(), rpc_protocol());

    assert_eq!(context.trait_ident.to_string(), "LedgerApi");
    assert!(context.default_codec.is_none());
    assert!(context.docs.is_empty());
    assert_eq!(context.protocol.name.value(), "rpc");
}

#[test]
fn context_setters_keep_their_values() {
    let context = SpecContext::new(parse_quote!(LedgerApi), Paths::upwell(), rpc_protocol())
        .with_default_codec(parse_quote!(Json))
        .with_docs(vec![parse_quote!(#[doc = "x"])]);

    assert_eq!(
        context.default_codec.map(|codec| text(&codec)),
        Some(text(&quote!(Json)))
    );
    assert_eq!(context.docs.len(), 1);
}
