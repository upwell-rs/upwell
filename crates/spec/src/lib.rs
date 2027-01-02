//! The Upwell service-spec contract.
//!
//! A `#[spec]` trait is an ordinary trait that describes a service by its operations: the methods
//! with an attribute of the spec's protocol, such as `#[rpc]` or `#[get("/x")]`. Its other methods are
//! plain Rust. The trait may be generic, so that one describes a shape many services share, and every
//! `impl` of it for concrete types is a service with an address of its own.
//!
//! This crate holds the
//! protocol-neutral types that description lowers to: [`Operation`] and its [`Shape`], the static
//! [`SpecDescriptor`] and [`OpDescriptor`] that describe a spec, the [`SpecClient`] trait of the
//! generated clients, the [`SpecInstance`] that says which implementation one calls, and the
//! [`CallableWith`] marker. It has no dependencies, so a browser client
//! can share the spec types of a server.

mod callable;
mod client;
mod descriptor;
mod instance;
mod operation;
mod shape;

pub use callable::CallableWith;
pub use client::SpecClient;
pub use descriptor::{OpDescriptor, SpecDescriptor};
pub use instance::SpecInstance;
pub use operation::Operation;
pub use shape::Shape;

#[doc(hidden)]
pub mod __private;
