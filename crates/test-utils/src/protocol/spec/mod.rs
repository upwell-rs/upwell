//! The runtime half of the test protocol's service specs.
//!
//! `#[test_spec]` in `upwell-test-macros` lowers a trait to these types: a [`TestSpecCall`] is
//! the context an operation is called with, and [`TestRoutes`] is what the trait registers, one
//! [`TestOpRoute`] per operation. Values travel as [`TestMessage`]s, with no wire format.
//! [`with_call`] sets up a test that calls them. [`TestTransport`] is what a generated client
//! calls over.

mod call;
mod harness;
mod message;
mod routes;
mod transport;

pub use call::TestSpecCall;
pub use harness::with_call;
pub use message::{TestMessage, UnexpectedMessage};
pub use routes::{TestOpCall, TestOpRoute, TestReply, TestRoutes};
pub use transport::TestTransport;

#[cfg(test)]
mod tests;
