//! The impl-block mode for a trait impl, `#[handlers] impl Spec for T`: the block stays an
//! ordinary trait impl, and the implementation is registered beside it.
//!
//! A protocol takes part through [`ParseSpecImpl`], the analogue of
//! [`ParseMethod`](crate::ParseMethod) for a trait impl.

mod expand;
mod extend;
mod markers;
mod register;

pub(super) use expand::expand;
pub use extend::{ContextParam, ContextResolution, ParseSpecImpl, SpecImplProtocol};
