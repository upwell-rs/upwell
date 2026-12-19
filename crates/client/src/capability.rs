//! The capability contract.
//!
//! A protocol implements the traits it supports. The serialization bounds are expressed through
//! `Encodes`/`Decodes` on `Self`, so the message types are whatever the protocol can carry, never
//! a fixed serde bound.

use std::future::Future;

use futures::Stream;

use crate::codec::{Decodes, Encodes};
use crate::error::ClientError;
use crate::markers::{MaybeSend, MaybeSync};
use crate::stream_arg::StreamArg;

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
