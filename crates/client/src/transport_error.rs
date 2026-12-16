//! The minimal transport failure a client call can report.

use thiserror::Error;

/// A failure below the protocol: the connection or the byte-level exchange, before any status
/// or body is interpreted.
///
/// A protocol with richer transport errors converts them into this type at its boundary.
#[derive(Debug, Error)]
pub enum TransportError {
    /// The connection was closed before the call completed.
    #[error("transport is closed")]
    Closed,

    /// An I/O failure on the connection.
    #[error("transport io error: {0}")]
    Io(#[from] std::io::Error),

    /// A message could not be serialized for the wire.
    #[error("serialization error: {0}")]
    Serialization(String),
}
