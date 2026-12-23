//! The Upwell service-spec contract.
//!
//! A `#[spec]` trait describes a service by its operations. This crate holds the
//! protocol-neutral types that description lowers to: [`Operation`] and its [`Shape`], the static
//! [`SpecDescriptor`] and [`OpDescriptor`] that describe a spec, and the [`CallableWith`] marker.
//! It has no dependencies, so a browser client can share the spec types of a server.

mod callable;
mod descriptor;
mod operation;
mod shape;

pub use callable::CallableWith;
pub use descriptor::{OpDescriptor, SpecDescriptor};
pub use operation::Operation;
pub use shape::Shape;
