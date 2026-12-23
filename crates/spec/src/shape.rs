//! The call shape of an operation.

/// The call shape of an operation: how many messages flow in each direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// One request, one response.
    Unary,
    /// One request, a stream of responses.
    ServerStreaming,
    /// A stream of requests, one response.
    ClientStreaming,
    /// A stream of requests and a stream of responses.
    Bidi,
    /// A message a protocol defines outside the four call shapes above.
    Message,
}
