//! The protocol-agnostic generated **client** — a framework responsibility.
//!
//! The generated `{Service}Client<C>` is transport-generic, and each of its methods is bounded by
//! the capability it calls. It roots entirely at `::upwell::client::*` (the agnostic capability
//! contract), so the same client works over any protocol that supplies those capabilities. The
//! framework therefore **owns the client generation**; a protocol macro only describes each method
//! as a [`ClientMethod`] *hint* — returned as a byproduct of its
//! [`ParseMethod::parse_method`](crate::ParseMethod::parse_method) — and the framework
//! assembles the method bodies and bounds and emits the client from those hints.
//!
//! Why a hint and not the finished code: most of the type extraction (the request body, the
//! streamed item types, the error model) flows through *protocol-specific* extractors — RPC's
//! `Payload<T>` / `Streaming<T>` / `ResponseError` — so the protocol resolves the types; the
//! framework owns the (non-trivial, agnostic) assembly of the call signature and body.

mod builder;
mod form;
mod generate;
mod method;

pub use form::{ClientForm, spec_client_generics, transport_ident, transport_param};
pub(crate) use form::{holder_param, instance_param, with_holder, with_instance, with_transport};
pub(crate) use generate::spec_client_ident;
pub use generate::{
    client_ident, client_method_bounds, client_method_tokens, generate_client, spec_client_impl,
};
pub use method::{Capability, ClientMethod};

#[cfg(test)]
pub(crate) mod tests;
