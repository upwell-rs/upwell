//! The `#[spec]` seam: the base arguments of a spec macro and the trait a protocol implements
//! to lower a service trait.
//!
//! A protocol exports its own `#[spec]` as [`SpecArgs<Ext>`], the way `#[handlers]` is
//! [`MethodArgs<Ext>`](crate::methods::MethodArgs). The extension parses its own keys through
//! [`ParseKeyed`](crate::extend::ParseKeyed) and describes its protocol and operations through
//! [`ParseSpecMethod`].

mod args;
mod extend;

pub use args::SpecArgs;
pub use extend::{ParseSpecMethod, SpecContext, SpecOp, SpecProtocol, SpecShape};
