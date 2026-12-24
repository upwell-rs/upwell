//! The Upwell service-spec contract.
//!
//! A `#[spec]` trait describes a service by its operations. This crate holds the
//! protocol-neutral types that description lowers to: [`Operation`] and its [`Shape`], the static
//! [`SpecDescriptor`] and [`OpDescriptor`] that describe a spec, the [`SpecClient`] trait of the
//! generated clients, and the [`CallableWith`] marker. It has no dependencies, so a browser client
//! can share the spec types of a server.

mod callable;
mod client;
mod descriptor;
mod operation;
mod shape;

pub use callable::CallableWith;
pub use client::SpecClient;
pub use descriptor::{OpDescriptor, SpecDescriptor};
pub use operation::Operation;
pub use shape::Shape;

/// What generated code names. It is no public API and changes without notice.
#[doc(hidden)]
pub mod __private {
    /// Keeps [`CallableWith`](crate::CallableWith) to the impls `#[spec]` generates.
    pub trait Sealed<C: ?Sized> {}
}
