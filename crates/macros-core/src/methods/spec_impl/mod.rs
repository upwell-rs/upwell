//! The impl-block mode for a trait impl, `#[handlers] impl Spec for T`: the block stays an
//! ordinary trait impl, and the implementation is registered beside it.
//!
//! A method may have parameters the spec does not have, whose values the call provides. Such a
//! method is split: the trait method has the signature of the spec and resolves them from the
//! ambient invocation, an override of the call bridge resolves them from the call context, and
//! both call the body, a method of a hidden trait.
//!
//! A protocol takes part through [`ParseSpecImpl`], the analogue of
//! [`ParseMethod`](crate::ParseMethod) for a trait impl.

mod check;
mod classify;
mod expand;
mod extend;
mod markers;
mod register;
mod split;

pub(super) use expand::expand;
pub use extend::{
    ContextParam, ContextResolution, ParseSpecImpl, SpecImplProtocol, address_const_ident,
};
