//! The marker that a call context can carry an operation.

use crate::Operation;

/// Marks that the call context `C` can carry the operation `Self`.
///
/// In v1 this is a marker with no methods. It lets shared client code bound a generic parameter
/// on an operation, such as `Record: CallableWith<C>`, without naming a protocol's capability
/// traits.
pub trait CallableWith<C: ?Sized>: Operation {}
