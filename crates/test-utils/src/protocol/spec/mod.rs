//! The runtime half of the test protocol's service specs.
//!
//! `#[test_spec]` in `upwell-test-macros` lowers a trait to these types: a [`TestSpecCall`] is
//! the context an operation is called with, and [`TestRoutes`] is what the trait registers, one
//! [`TestOpRoute`] per operation. Values travel as [`TestMessage`]s, with no wire format.

mod call;
mod message;
mod routes;

pub use call::TestSpecCall;
pub use message::{TestMessage, UnexpectedMessage};
pub use routes::{TestOpCall, TestOpRoute, TestReply, TestRoutes};

#[cfg(test)]
mod tests;
