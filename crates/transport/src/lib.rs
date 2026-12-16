//! Transport layer for Upwell: the [`Transport`]/[`Connection`]/[`Respond`]
//! abstraction, the length-prefixed wire [`protocol`], and concrete transports
//! (TCP, Unix sockets, in-memory).
//!
//! The daemon is generic over [`Transport`]; a transport yields [`Connection`]s,
//! each of which yields `(IncomingCall, Responder)` pairs. Correlation ids live
//! entirely here — the daemon never sees them.
//!
//! Usually consumed through the `upwell` facade crate.

#[cfg(feature = "di")]
mod di;
pub mod error;
pub mod frame;
pub mod protocol;
pub mod transport;
// Concrete socket/in-memory transports drive `tokio::net`/`mio`, unsupported on wasm. The
// `Transport`/`Connection` traits (in `transport`) stay available; only the impls are gated.
#[cfg(not(target_family = "wasm"))]
pub mod transports;

pub use error::{Error, Result};
pub use frame::{CallId, CallResult, IncomingCall, PeerInfo};
#[cfg(not(target_family = "wasm"))]
pub use protocol::codec::{
    DEFAULT_MAX_FRAME_LEN, DEFAULT_READ_IDLE_TIMEOUT, FrameConfig, MessageReader,
};
pub use protocol::{WireMessage, WireOutcome, WireRequest, WireResponse};
pub use transport::{Connection, Respond, RespondStream, ResponseSink, Transport};
#[cfg(not(target_family = "wasm"))]
pub use transports::{
    MemoryCall, MemoryClient, MemoryConnection, MemoryConnectionHandle, MemoryResponder,
    MemorySink, MemoryTransport, ServerEvent, StreamConfig, StreamConnection, StreamResponder,
    StreamSink, TcpConnection, TcpResponder, TcpTransport,
};
pub use upwell_client::{CodecError, Decodes, Encodes};
pub use upwell_client::{Flags, PredefinedCode, StatusCode};
pub use upwell_client::{StreamDecode, StreamDecodeError, StreamEncode, StreamEncodeError};
pub use upwell_client::{codec, status, stream_codec};

#[cfg(unix)]
pub use transports::{UnixConnection, UnixResponder, UnixTransport};
