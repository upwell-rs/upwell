//! The runtime half of the test protocol's service specs.
//!
//! `#[test_spec]` in `upwell-test-macros` lowers a trait to these types: a [`TestSpecCall`] is
//! the context an operation is called with, and [`TestRoutes`] is what the trait registers, one
//! [`TestOpRoute`] per operation. Values travel as [`TestMessage`]s, with no wire format.
//! [`with_call`] sets up a test that calls them, and [`with_session`] one that calls them on a
//! connection. `#[test_handlers]` adds an implementation to [`SPEC_IMPLS`]; its operations may take
//! [`Inject`] and `#[context]` parameters, which the call provides. [`TestTransport`] is
//! what a generated client calls over: to replies a test queued, or to a [`TestSpecServer`] with
//! registered implementations. It
//! gives the responses of a streaming call as [`TestResponses`], and [`streamed`] makes a stream of
//! requests.

mod call;
mod dispatch;
mod harness;
mod message;
mod registry;
mod routes;
mod streaming;
mod transport;

pub use call::{Inject, TestSpecCall};
pub use dispatch::{TestDispatchError, TestSpecServer};
pub use harness::{with_call, with_session};
pub use message::{TestAnswer, TestMessage, UnexpectedMessage};
pub use registry::{SPEC_IMPLS, TestSpecImpl};
pub use routes::{TestOpCall, TestOpRoute, TestReply, TestRoutes};
pub use streaming::{TestResponses, streamed};
pub use transport::TestTransport;

#[cfg(test)]
mod tests;
