//! A trait method that carries a marker of the protocol, and so is an operation.

use syn::ext::IdentExt as _;
use syn::{Attribute, Ident, Signature, TraitItemFn, Type};

use crate::attr::attrs_named;

use super::SpecOp;

/// What the lowering of a method read from its signature.
pub(super) struct Lowered {
    /// The names of the parameters after `&self`, in order.
    pub(super) params: Vec<Ident>,
    /// The type the operation returns, which its future resolves to.
    pub(super) output: Type,
}

/// A marked method after its lowering, with the protocol's description of it.
pub(super) struct ClaimedOp {
    /// The method's lowered signature.
    pub(super) sig: Signature,
    /// What the lowering read from the signature.
    pub(super) lowered: Lowered,
    /// The method's `#[doc]` attributes, which its client method repeats.
    pub(super) docs: Vec<Attribute>,
    /// The method's `#[cfg]` attributes, which every item generated for it repeats.
    pub(super) cfgs: Vec<Attribute>,
    /// The method's `#[deprecated]` attribute, which its client method repeats.
    pub(super) deprecated: Vec<Attribute>,
    /// The protocol's description.
    pub(super) op: SpecOp,
}

impl ClaimedOp {
    /// Records the lowered `method`, from which the lowering read `lowered`, as the
    /// operation `op`.
    pub(super) fn new(method: &TraitItemFn, lowered: Lowered, op: SpecOp) -> Self {
        let docs = attrs_named(&method.attrs, "doc");
        let cfgs = attrs_named(&method.attrs, "cfg");
        let deprecated = attrs_named(&method.attrs, "deprecated");

        Self {
            sig: method.sig.clone(),
            lowered,
            docs,
            cfgs,
            deprecated,
            op,
        }
    }

    /// The operation's name: the method's name, without the prefix of a raw identifier.
    pub(super) fn name(&self) -> String {
        self.sig.ident.unraw().to_string()
    }
}
