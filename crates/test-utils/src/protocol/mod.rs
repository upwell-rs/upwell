//! A protocol for testing the framework core without a wire format.
//!
//! [`TestProtocol`] declares a session scope, [`TestConnection`], and a request scope below it,
//! [`TestRequest`], with the ranks, parents and generations of the RPC protocol's `Connection`
//! and `Request`. It seeds a [`TestPeer`] into every connection and a [`TestHead`] into a
//! request when something reads it.
//!
//! A test builds a [`TestApp`], serves it with [`TestProtocolServer`] (or drives a built app's
//! runtime with [`TestDriver::new`]), opens [`TestSession`]s and makes requests on them:
//!
//! - [`TestSession::call`] runs a closure of injectable targets in a fresh request scope, as a
//!   handler runs, and returns what it returns;
//! - [`TestSession::request`] adds an entry, seeds or a head first, and
//!   [`TestRequestBuilder::start`] drives the request step by step through a [`TestCall`].
//!
//! [`spec`] is the runtime half of its service specs, whose macros live in `upwell-test-macros`.
//!
//! It is built only on `upwell-app`, `upwell-di` and `upwell-core`, never on the `upwell` facade,
//! so the facade's own tests can depend on it without compiling the facade twice.

mod call;
mod definition;
mod driver;
mod scopes;
mod seeds;
mod server;
pub mod spec;

pub use call::TestCall;
pub use definition::{PreparedTestProtocol, TestApp, TestEndpoint, TestProtocol, TestRuntime};
pub use driver::{TestDriver, TestRequestBuilder, TestSession};
pub use scopes::{SCOPE_TOPOLOGY, TestConnection, TestRequest, TestTarget};
pub use seeds::{TestHead, TestPeer};
pub use server::TestProtocolServer;

#[cfg(test)]
mod tests;
