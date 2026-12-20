//! The Upwell protocol-agnostic client *contract*.
//!
//! The framework implements no client calls. It defines **capabilities** a protocol may
//! support — one trait each — and a protocol (`upwell-rpc`, a future HTTP binding, …)
//! implements the subset it can. A protocol *declares* support by implementing a capability
//! and *refuses* by simply not: a client-streaming call over HTTP/1.1 is then a compile
//! error — a protocol limitation expressed in the type system, never a framework limit.
//!
//! | Capability | trait | HTTP/1.1 | HTTP/2 | gRPC | custom RPC |
//! |---|---|:-:|:-:|:-:|:-:|
//! | one req → one resp | [`Unary`] | ✓ | ✓ | ✓ | ✓ |
//! | one req → many resp | [`ServerStreaming`] | ✓ | ✓ | ✓ | ✓ |
//! | many req → one resp | [`ClientStreaming`] | — | ✓ | ✓ | ✓ |
//! | many req ↔ many resp | [`BidiStreaming`] | — | ✓ | ✓ | ✓ |
//!
//! The protocol owns **everything** behind each method: body encoding and parsing, framing,
//! routing, and streaming. A streaming capability returns the protocol's own response
//! [`Stream`](futures::Stream) as an associated type — a real contract that the result *is* a stream of
//! decoded items, not an opaque box that would pretend any stream fits.
//!
//! A generated client (`FooClient<C>`) bounds `C` on exactly the capabilities its RPCs need
//! and delegates to them, so the same generated code runs over any protocol providing those
//! capabilities.
//!
//! The framework assumes **no serialization**: it never bounds a message on `serde` (a
//! protocol might use rkyv, protobuf, …). Instead a protocol declares what it can carry by
//! implementing [`Encodes<T>`] / [`Decodes<T>`] for those message types (typically a blanket
//! `impl<T: Serialize> Encodes<T>`, or `impl<T: Archive> Encodes<T>`, …). A capability method
//! is bound `where Self: Encodes<Req> + Decodes<Resp>`, so a message the protocol cannot
//! serialize is a compile error — protocol-defined, never framework-assumed.

mod capability;
pub mod codec;
mod error;
mod markers;
pub mod status;
mod stream_arg;
pub mod stream_codec;
mod transport_error;

pub use capability::{BidiStreaming, ClientStreaming, ServerStreaming, Transport, Unary};
pub use codec::{CodecError, Decodes, Encodes, FormatTransport};
pub use error::{ClientError, ErrorBody, Raw, retype};
pub use markers::{MaybeSend, MaybeSync};
pub use status::{Flags, PredefinedCode, StatusCode};
pub use stream_arg::StreamArg;
pub use stream_codec::{StreamDecode, StreamDecodeError, StreamEncode, StreamEncodeError};
pub use transport_error::TransportError;
