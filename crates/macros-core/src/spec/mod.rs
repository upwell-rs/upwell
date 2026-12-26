//! The `#[spec]` seam: the base arguments of a spec macro, the trait a protocol implements to
//! lower a service trait, and the expansion that joins them.
//!
//! A protocol exports its own `#[spec]` as [`SpecArgs<Ext>`] over [`expand`], the way
//! `#[handlers]` is [`MethodArgs<Ext>`](crate::methods::MethodArgs) over
//! [`methods::expand`](crate::methods::expand). The extension parses its own keys through
//! [`ParseKeyed`](crate::extend::ParseKeyed) and describes its protocol and operations through
//! [`ParseSpecMethod`].

mod accessors;
mod args;
mod body;
mod bridge;
mod carried;
mod client;
mod descriptor;
mod expand;
mod expectation;
mod extend;
mod features;
mod generics;
mod lower;
mod marker;
mod names;
mod operation;
mod ops;
mod scope;
mod supertraits;
mod types;

pub(crate) use accessors::client_arguments;
pub use args::SpecArgs;
pub(crate) use bridge::{SERVER_CONST, SPEC_CONST, bridge_signature};
pub use bridge::{bridge_ident, call_context_ident, registration_const_ident};
pub use expand::expand;
pub use extend::{OpTypes, ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape};
pub(crate) use features::{SpecFeature, declaration_check};
pub(crate) use generics::names_self;
pub(crate) use lower::{reject_cfg_attr, reject_conditional};
pub use names::marker_ident;
pub(crate) use supertraits::{path_text, without_arguments};
