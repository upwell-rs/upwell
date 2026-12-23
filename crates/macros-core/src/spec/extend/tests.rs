use syn::ItemTrait;

use crate::client::Capability;
use crate::extend::NoExt;
use crate::paths::Paths;

use super::{ParseSpecMethod, SpecShape};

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
