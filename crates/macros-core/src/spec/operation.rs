//! A trait method a protocol claimed as an operation.

use syn::{Attribute, Ident, Signature, TraitItemFn};

use super::SpecOp;

/// A claimed method after its lowering, with the protocol's description of it.
pub(super) struct ClaimedOp {
    /// The method's lowered signature.
    pub(super) sig: Signature,
    /// The names of the parameters after `&self`, in order.
    pub(super) params: Vec<Ident>,
    /// The method's `#[cfg]` attributes, which every item generated for it repeats.
    pub(super) cfgs: Vec<Attribute>,
    /// The protocol's description.
    pub(super) op: SpecOp,
}

impl ClaimedOp {
    /// Records the lowered `method`, whose parameters are named `params`, as the operation `op`.
    pub(super) fn new(method: &TraitItemFn, params: Vec<Ident>, op: SpecOp) -> Self {
        let cfgs = method
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("cfg"))
            .cloned()
            .collect();

        Self {
            sig: method.sig.clone(),
            params,
            cfgs,
            op,
        }
    }
}
