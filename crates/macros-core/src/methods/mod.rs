//! The base impl-block macro: `MethodArgs<Ext>` and its expansion state machine.
//!
//! `#[methods]` is `MethodArgs<NoExt>`: it claims `#[init]` constructors, the `#[replace]`,
//! `#[transition]` and `#[hot_update]` transition recipes, and `#[hook]` methods on any
//! component. `#[handlers]` is `MethodArgs<Rpcs>` — the *same* base plus the RPC
//! extension — so handlers also supports init and hooks, and adds RPC registration on top.
//!
//! Expansion is a state machine over the extension ([`ParseKeyed`] → [`ParseItem<ItemImpl>`] →
//! [`ParseMethod`] per method → [`ToTokens`]): the base claims its factory markers and `#[hook]`, delegates
//! every other method to the extension, emits its own output, and appends the extension's.
//!
//! A trait impl takes another way through [`ParseSpecImpl`]: it registers an implementation of a
//! `#[spec]` trait and has none of the above.
//!
//! [`ParseKeyed`]: crate::ParseKeyed
//! [`ParseItem<ItemImpl>`]: crate::ParseItem
//! [`ParseMethod`]: crate::ParseMethod
//! [`ToTokens`]: quote::ToTokens

mod args;
mod expand;
mod factory;
mod init;
mod init_params;
mod recipe;
mod self_ty;
mod spec_impl;

pub use args::MethodArgs;
pub use expand::expand;
pub use self_ty::self_ty_ident;
pub(crate) use self_ty::ungrouped;
pub use spec_impl::{
    ContextParam, ContextResolution, ParseSpecImpl, SpecImplProtocol, address_const_ident,
};
