use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Ident, ItemTrait, TraitItemFn, parse_quote};

use crate::client::Capability;
pub(in crate::spec) use crate::client::tests::record_client;
use crate::extend::NoExt;
use crate::paths::Paths;
use crate::spec::lower;
use crate::spec::operation::ClaimedOp;

use super::{OpTypes, ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape};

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

#[test]
fn an_operation_without_a_protocol_is_rejected() {
    let mut method = parse_quote!(
        async fn record(&self);
    );
    let error = NoExt
        .parse_spec_method(&mut method, &ledger_context())
        .err();

    assert_eq!(
        error.map(|error| error.to_string()),
        Some("`#[spec]` needs a protocol".into())
    );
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
    context_in(parse_quote!(ledger_api))
}

/// [`ledger_context`] of a spec whose markers are in `module`.
fn context_in(module: Ident) -> SpecContext {
    SpecContext::new(
        parse_quote!(LedgerApi),
        Paths::upwell(),
        rpc_protocol(),
        module,
    )
}

/// The types of an operation that takes and gives nothing and cannot fail.
pub(in crate::spec) fn unit_types() -> OpTypes {
    OpTypes::new(
        parse_quote!(()),
        parse_quote!(()),
        parse_quote!(::core::convert::Infallible),
    )
}

/// The types of an operation of the ledger that records a transaction and can fail.
pub(in crate::spec) fn ledger_types() -> OpTypes {
    OpTypes::new(
        parse_quote!(RecordTx),
        parse_quote!(Recorded),
        parse_quote!(LedgerError),
    )
}

/// `method`, lowered and claimed as a unary operation with a client method and unit types, which
/// `describe` completes.
pub(in crate::spec) fn claimed(
    mut method: TraitItemFn,
    describe: impl FnOnce(SpecOp) -> SpecOp,
) -> ClaimedOp {
    let lowered = lower::lower_method(&mut method).expect("the method is an operation");
    let op = SpecOp::new(SpecShape::Unary, unit_types()).with_client(record_client());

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
    assert!(protocol.markers.is_empty());
    assert_eq!(
        protocol.with_markers(&["get", "post"]).markers,
        ["get", "post"]
    );
}

#[test]
fn a_new_operation_has_its_types_and_neither_client_nor_bodies() {
    let op = SpecOp::new(SpecShape::Message, ledger_types());

    assert!(op.client.is_none());
    assert_eq!(op.shape, SpecShape::Message);
    assert_eq!(text(&op.types.input), "RecordTx");
    assert_eq!(text(&op.types.output), "Recorded");
    assert_eq!(text(&op.types.error), "LedgerError");
    assert!(op.dispatch.is_empty());
    assert!(op.route.is_empty());
    assert!(op.op_impls.is_empty());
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
        let error = called.check_client_shape(&ident).err();

        assert_eq!(
            error.map(|error| error.to_string()).as_deref(),
            expected,
            "{shape:?}"
        );
        assert!(uncalled.check_client_shape(&ident).is_ok());
    }
}

#[test]
fn every_operation_setter_sets_its_field() {
    let op = SpecOp::new(SpecShape::Unary, unit_types())
        .with_client(record_client())
        .with_dispatch(quote!(dispatch))
        .with_route(quote!(route))
        .with_op_impls(quote!(impls));
    let fields: [&TokenStream; 3] = [&op.dispatch, &op.route, &op.op_impls];

    assert_eq!(
        op.client.map(|client| client.path),
        Some("Ledger.record".into())
    );
    assert_eq!(
        fields.map(ToString::to_string),
        ["dispatch", "route", "impls"]
    );
}

#[test]
fn a_context_keeps_what_it_was_given() {
    let context = context_in(parse_quote!(ledger_ops));

    assert_eq!(context.trait_ident, "LedgerApi");
    assert_eq!(context.module, "ledger_ops");
    assert_eq!(context.protocol.name.value(), "rpc");
    assert!(context.docs.is_empty());
    assert_eq!(
        context
            .with_docs(vec![parse_quote!(#[doc = "x"])])
            .docs
            .len(),
        1
    );
}

#[test]
fn a_marker_is_named_by_its_path_in_the_module() {
    let context = context_in(parse_quote!(r#match));
    let marker = context
        .marker_ty(&parse_quote!(r#move))
        .expect("it names a marker");

    assert_eq!(text(&marker), text(&quote!(r#match::Move)));
    assert!(context.marker_ty(&parse_quote!(self_)).is_err());
}

#[test]
fn a_generic_trait_and_its_markers_are_named_with_its_parameters() {
    let item: ItemTrait = parse_quote!(
        trait LedgerApi<T: Clone, const N: usize> {}
    );
    let plain = ledger_context();
    let generic = ledger_context().with_generics(item.generics.clone());
    let marker = generic
        .marker_ty(&parse_quote!(record))
        .expect("it names a marker");

    assert!(plain.generics().params.is_empty());
    assert_eq!(text(&plain.trait_path()), "LedgerApi");
    assert_eq!(text(generic.generics()), text(&item.generics));
    assert_eq!(text(&generic.trait_path()), text(&quote!(LedgerApi<T, N>)));
    assert_eq!(text(&marker), text(&quote!(ledger_api::Record<T, N>)));
}

#[test]
fn the_address_of_an_instance_is_read_from_the_clients_type() {
    assert_eq!(
        ledger_context().instance_address().to_string(),
        quote!(<__UpwellInstance as ::upwell::spec::SpecInstance>::ADDRESS).to_string()
    );
}
