//! The trait one operation of a spec implements.

use crate::{Shape, SpecDescriptor};

#[cfg(test)]
mod tests;

/// One operation of a spec: a name, a call shape and the types it carries.
///
/// The associated types have no bounds, so a protocol decides what it can encode. A
/// `#[spec]` trait lowers each of its operations to a marker type that implements this trait.
pub trait Operation: 'static {
    /// The operation's name.
    const NAME: &'static str;
    /// The operation's call shape.
    const SHAPE: Shape;
    /// The spec the operation belongs to.
    const SPEC: &'static SpecDescriptor;
    /// The request type.
    type Input;
    /// The response type.
    type Output;
    /// The error type.
    type Error;
}
