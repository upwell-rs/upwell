//! What generated code names. It is no public API and changes without notice.

mod message;
mod operation;
mod protocol;

pub use operation::assert_operation;
pub use protocol::assert_protocol;

/// Keeps [`CallableWith`](crate::CallableWith) to the impls `#[spec]` generates.
pub trait Sealed<C: ?Sized> {}
