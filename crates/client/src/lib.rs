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
//! [`Stream`] as an associated type — a real contract that the result *is* a stream of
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

use std::future::Future;
use std::marker::PhantomData;

use futures::Stream;

pub mod codec;
pub mod status;
pub mod stream_codec;
mod transport_error;

pub use codec::{CodecError, Decodes, Encodes};
pub use status::{Flags, PredefinedCode, StatusCode};
pub use stream_codec::{StreamDecode, StreamDecodeError, StreamEncode, StreamEncodeError};
pub use transport_error::TransportError;

// ---------------------------------------------------------------------------
// Target-conditional thread-safety markers. Natively the client contract keeps
// its `Send`/`Sync` guarantees; on `wasm32-unknown-unknown` the futures a `fetch`
// backend produces are `!Send`, so the bounds relax to a no-op there. Only the
// unary path uses these (streaming stays `Send`, its impls are native-only).
// ---------------------------------------------------------------------------

/// `Send` on every target except `wasm`, where it is an unconstrained no-op.
#[cfg(not(target_family = "wasm"))]
pub trait MaybeSend: Send {}
#[cfg(not(target_family = "wasm"))]
impl<T: Send> MaybeSend for T {}

/// On `wasm` a `fetch` future is `!Send`; the bound must not require `Send`.
#[cfg(target_family = "wasm")]
pub trait MaybeSend {}
#[cfg(target_family = "wasm")]
impl<T> MaybeSend for T {}

/// `Sync` on every target except `wasm`, where it is an unconstrained no-op.
#[cfg(not(target_family = "wasm"))]
pub trait MaybeSync: Sync {}
#[cfg(not(target_family = "wasm"))]
impl<T: Sync> MaybeSync for T {}

/// On `wasm` the transport holds `!Sync` JS handles; the bound must not require `Sync`.
#[cfg(target_family = "wasm")]
pub trait MaybeSync {}
#[cfg(target_family = "wasm")]
impl<T> MaybeSync for T {}

// ---------------------------------------------------------------------------
// Shared vocabulary: error currency and the streaming-input wrapper. These are
// protocol-neutral, so they live in the contract crate.
// ---------------------------------------------------------------------------

/// Marker for an error body whose payload type is not known statically (the generic call
/// path). Typed clients substitute the method's declared error type.
#[derive(Debug, Clone, Copy)]
pub struct Raw;

/// `Send`/`Sync`-preserving phantom marker that doesn't bind its type to the owning struct
/// (the markers are only carried for type inference).
type Variance<T> = PhantomData<fn() -> T>;

/// The client mirror of the server's error response: a protocol-defined status `S` plus the raw
/// error body bytes. The status is opaque to the framework (the protocol picks `S`; RPC uses its
/// packed `transport::StatusCode`, HTTP uses `http::StatusCode`) — only the caller interprets it.
/// The body is deserialized into `T` lazily and best-effort, so a body the handler serialized as a
/// different type (or as raw, non-postcard bytes) degrades to a failed `deserialize` while
/// `code`/`raw` stay usable.
pub struct ErrorBody<S, T = Raw> {
    code: S,
    body: Vec<u8>,
    _marker: Variance<T>,
}

impl<S, T> ErrorBody<S, T> {
    /// Wraps a status and raw body bytes. Public so protocol impls can build it.
    pub fn new(code: S, body: Vec<u8>) -> Self {
        Self {
            code,
            body,
            _marker: PhantomData,
        }
    }

    /// The protocol-defined status. Opaque to the framework; the caller interprets it.
    pub fn code(&self) -> S
    where
        S: Copy,
    {
        self.code
    }

    pub fn raw(&self) -> &[u8] {
        &self.body
    }

    pub fn into_raw(self) -> Vec<u8> {
        self.body
    }

    /// Decodes the error body with the protocol transport that produced the call.
    ///
    /// Error bodies deliberately remain raw until the caller asks for `T`: the status is useful
    /// even when a server returned a fallback body or a body encoded by a different handler. Pass
    /// the same transport/backend used for the request so decoding follows that protocol's codec
    /// (postcard for RPC, JSON for the bundled HTTP clients, or a custom codec).
    ///
    /// A decoding failure does not modify this value; [`code`](Self::code) and
    /// [`raw`](Self::raw) remain available for fallback handling.
    pub fn deserialize<D>(&self, decoder: &D) -> Result<T, CodecError>
    where
        D: Decodes<T>,
    {
        decoder.decode(self.body.clone())
    }

    /// Consumes this error body and decodes it with the protocol transport that produced the call.
    /// Unlike [`deserialize`](Self::deserialize), this avoids cloning the raw bytes.
    pub fn into_deserialized<D>(self, decoder: &D) -> Result<T, CodecError>
    where
        D: Decodes<T>,
    {
        decoder.decode(self.body)
    }

    /// Re-types the body marker without touching the bytes (or the status), e.g. to attach a known
    /// body type to an otherwise [`Raw`] error.
    pub fn cast<U>(self) -> ErrorBody<S, U> {
        ErrorBody::new(self.code, self.body)
    }
}

impl<S: Clone, T> Clone for ErrorBody<S, T> {
    fn clone(&self) -> Self {
        Self::new(self.code.clone(), self.body.clone())
    }
}

impl<S: std::fmt::Debug, T> std::fmt::Debug for ErrorBody<S, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorBody")
            .field("code", &self.code)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Everything that can go wrong on a client call. Generic over the error body type `E` so
/// typed clients surface an [`ErrorBody<E>`] with a ready [`deserialize`](ErrorBody::deserialize);
/// the generic path leaves it [`Raw`].
///
/// Debug/Display/Error are implemented by hand so no bound is placed on `E` (it lives only as
/// a phantom marker inside [`ErrorBody`]).
#[non_exhaustive]
#[must_use]
pub enum ClientError<S, E = Raw> {
    Transport(TransportError),
    Encode(String),
    Decode(String),
    Remote(ErrorBody<S, E>),
    /// An HTTP-style redirect response surfaced without following it automatically.
    Redirect {
        /// Protocol-defined redirect status.
        status: S,
        /// Redirect destination when the response supplied one.
        location: Option<String>,
        /// Raw redirect response body.
        body: Vec<u8>,
    },
    ConnectionClosed,
    /// A request awaited its reply longer than the configured timeout — the call is abandoned
    /// (its pending slot dropped) rather than blocking until the connection eventually closes.
    Timeout,
}

impl<S> ClientError<S, Raw> {
    /// Re-types an untyped error's body marker (keeping its status `S`); used by generated clients
    /// to attach their declared error type.
    pub fn typed<E>(self) -> ClientError<S, E> {
        retype(self)
    }
}

impl<S, E> ClientError<S, E> {
    /// Returns redirect response details without consuming the error.
    pub fn redirect(&self) -> Option<(&S, Option<&str>, &[u8])> {
        match self {
            Self::Redirect {
                status,
                location,
                body,
            } => Some((status, location.as_deref(), body)),
            _ => None,
        }
    }
}

impl<S: std::fmt::Debug, E> std::fmt::Debug for ClientError<S, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Transport(e) => f.debug_tuple("Transport").field(e).finish(),

            ClientError::Encode(s) => f.debug_tuple("Encode").field(s).finish(),

            ClientError::Decode(s) => f.debug_tuple("Decode").field(s).finish(),

            ClientError::Remote(b) => f.debug_tuple("Remote").field(b).finish(),
            ClientError::Redirect {
                status,
                location,
                body,
            } => f
                .debug_struct("Redirect")
                .field("status", status)
                .field("location", location)
                .field("body_len", &body.len())
                .finish(),

            ClientError::ConnectionClosed => f.write_str("ConnectionClosed"),

            ClientError::Timeout => f.write_str("Timeout"),
        }
    }
}

impl<S: std::fmt::Debug, E> std::fmt::Display for ClientError<S, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Transport(e) => write!(f, "transport: {e}"),

            ClientError::Encode(s) => write!(f, "encoding request: {s}"),

            ClientError::Decode(s) => write!(f, "decoding response: {s}"),

            ClientError::Remote(b) => write!(f, "remote error (status {:?})", b.code),
            ClientError::Redirect {
                status, location, ..
            } => write!(
                f,
                "redirect response (status {status:?}, location {})",
                location.as_deref().unwrap_or("<missing>")
            ),

            ClientError::ConnectionClosed => write!(f, "connection closed before response"),

            ClientError::Timeout => write!(f, "timed out waiting for response"),
        }
    }
}

impl<S: std::fmt::Debug, E> std::error::Error for ClientError<S, E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ClientError::Transport(e) => Some(e),

            _ => None,
        }
    }
}

impl<S, E> From<TransportError> for ClientError<S, E> {
    fn from(e: TransportError) -> Self {
        ClientError::Transport(e)
    }
}

/// Re-labels an untyped error onto a typed error of the same shape, preserving its status `S`. The
/// only arm carrying `E` is `Remote`, whose body bytes are re-marked, not re-decoded. Used by
/// protocol impls and generated clients.
pub fn retype<S, E>(err: ClientError<S, Raw>) -> ClientError<S, E> {
    match err {
        ClientError::Transport(e) => ClientError::Transport(e),

        ClientError::Encode(s) => ClientError::Encode(s),

        ClientError::Decode(s) => ClientError::Decode(s),

        ClientError::Remote(b) => ClientError::Remote(b.cast()),
        ClientError::Redirect {
            status,
            location,
            body,
        } => ClientError::Redirect {
            status,
            location,
            body,
        },

        ClientError::ConnectionClosed => ClientError::ConnectionClosed,

        ClientError::Timeout => ClientError::Timeout,
    }
}

/// A boxed input stream a streaming-request capability accepts. Build one from any `Stream`
/// with `.into()` (or [`new`](Self::new)).
///
/// It deliberately does **not** implement `Stream` itself — that would collide with the
/// blanket `From<S: Stream>` against the reflexive `From<T> for T` — so capability methods
/// accept `impl Into<StreamArg>` and call [`into_inner`](Self::into_inner) to recover it.
pub struct StreamArg<T> {
    inner: std::pin::Pin<Box<dyn Stream<Item = T> + Send>>,
}

impl<T> StreamArg<T> {
    pub fn new<S>(stream: S) -> Self
    where
        S: Stream<Item = T> + Send + 'static,
    {
        Self {
            inner: Box::pin(stream),
        }
    }

    /// The boxed stream, ready to drive (it is itself a `Stream`).
    pub fn into_inner(self) -> std::pin::Pin<Box<dyn Stream<Item = T> + Send>> {
        self.inner
    }
}

impl<T, S> From<S> for StreamArg<T>
where
    S: Stream<Item = T> + Send + 'static,
{
    fn from(stream: S) -> Self {
        Self::new(stream)
    }
}

// ---------------------------------------------------------------------------
// The capability contract. A protocol implements the traits it supports; the
// serialization bounds are expressed through `Encodes`/`Decodes` on `Self`, so the
// message types are whatever the protocol can carry — never a fixed serde bound.
// ---------------------------------------------------------------------------

/// The base every capability shares: a transport carries a protocol-defined [`Status`](Self::Status)
/// on its errors. The framework never interprets it — it is set by the handler author and read by
/// the client caller — so it is a bare associated type with no bounds. RPC sets it to its packed
/// `transport::StatusCode`; HTTP sets it to `http::StatusCode`. Every capability requires this, so a
/// transport declares its status once and it threads through every call shape's errors.
pub trait Transport: MaybeSend + MaybeSync {
    /// The protocol-defined status carried on this transport's error responses. Opaque to the
    /// framework.
    type Status;
}

/// One request, one response. Every protocol supports this. The implementation owns body
/// encoding (via [`Encodes`]) and response parsing (via [`Decodes`]).
pub trait Unary: Transport {
    /// The request envelope this transport accepts, over a body type `B`.
    ///
    /// This is the seam that lets one generated client shape span very different wire
    /// protocols. A protocol that needs only a body passes it straight through
    /// (`type Request<B> = B`); a protocol that needs more — HTTP's method, headers, and
    /// path — wraps the body in its own envelope (`type Request<B> = HttpRequest<B>`), and
    /// its `unary` impl reads those fields off the *concrete* envelope (a method generic
    /// `Req` could not be destructured). A generated client pins the envelope per call with a
    /// `Unary<Request<B> = ..>` bound, so it composes the exact request its transport expects.
    type Request<B>;

    /// The response envelope this transport returns, over a decoded body `R`. The dual of
    /// [`Request`](Self::Request): RPC returns the body straight (`type Response<R> = R`); HTTP
    /// returns an `HttpResponse<R>` that carries the status and headers yet `Deref`s/`AsRef`s
    /// into `R`, so the body stays one `.` away while status/headers remain reachable. HTTP
    /// implementations may map non-success statuses into [`ClientError::Remote`] before decoding
    /// the success body. A generated client pins it with a `Response<R> = ..` bound.
    type Response<R>;

    fn unary<B, Resp, E>(
        &self,
        path: &str,
        request: Self::Request<B>,
    ) -> impl Future<Output = Result<Self::Response<Resp>, ClientError<Self::Status, E>>> + MaybeSend
    where
        Self: Encodes<B> + Decodes<Resp>,
        B: MaybeSend,
        Resp: MaybeSend;
}

/// One request, a stream of responses (HTTP/1.1 chunked/SSE, HTTP/2, gRPC, custom RPC). The
/// response stream is the protocol's own type — a contract that the result *is* a [`Stream`]
/// of decoded items, not a box.
pub trait ServerStreaming: Transport {
    /// The response stream this protocol yields for a server-streaming call. It exists only
    /// when the protocol can decode `Resp` — the decoding is the protocol's, in the stream.
    type Responses<Resp, E>: Stream<Item = Result<Resp, ClientError<Self::Status, E>>> + Send
    where
        Self: Decodes<Resp>;

    fn server_stream<Req, Resp, E>(
        &self,
        path: &str,
        request: Req,
    ) -> impl Future<Output = Result<Self::Responses<Resp, E>, ClientError<Self::Status, E>>> + Send
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send,
        Resp: Send;
}

/// A stream of requests, one response (HTTP/2, gRPC, custom RPC — *not* HTTP/1.1, which has
/// no streamed request body, so it does not implement this trait).
pub trait ClientStreaming: Transport {
    fn client_stream<Req, Resp, E, I>(
        &self,
        path: &str,
        requests: I,
    ) -> impl Future<Output = Result<Resp, ClientError<Self::Status, E>>> + Send
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send + 'static,
        Resp: Send,
        I: Into<StreamArg<Req>> + Send;
}

/// A bidirectional stream of requests and responses (HTTP/2, gRPC, custom RPC — *not*
/// HTTP/1.1). The request stream is pumped concurrently with reading the response stream.
pub trait BidiStreaming: Transport {
    /// The response stream this protocol yields for a bidirectional call. It exists only when
    /// the protocol can decode `Resp`.
    type Responses<Resp, E>: Stream<Item = Result<Resp, ClientError<Self::Status, E>>> + Send
    where
        Self: Decodes<Resp>;

    fn bidi_stream<Req, Resp, E, I>(
        &self,
        path: &str,
        requests: I,
    ) -> impl Future<Output = Result<Self::Responses<Resp, E>, ClientError<Self::Status, E>>> + Send
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send + 'static,
        Resp: Send,
        I: Into<StreamArg<Req>> + Send;
}

#[cfg(test)]
#[path = "lib/tests.rs"]
mod tests;
