//! The `reqwest` client backend.

#[cfg(not(target_family = "wasm"))]
use bytes::Bytes;
#[cfg(not(target_family = "wasm"))]
use futures::Stream;
#[cfg(not(target_family = "wasm"))]
use futures::StreamExt;
#[cfg(not(target_family = "wasm"))]
use futures::stream::BoxStream;
use std::sync::{Arc, RwLock};

use http::header::HeaderMap;
use http::{Request, Uri};
use serde::de::DeserializeOwned;
use upwell_client::{ClientError, MaybeSend, MaybeSync, Transport, Unary};
use upwell_client::{CodecError, Decodes, Encodes};

#[cfg(all(feature = "ws", feature = "client", not(target_family = "wasm")))]
use super::WebsocketClient;
use super::{ClientInterceptor, DefaultClientInterceptor, HttpBody, HttpResponse};
#[cfg(not(target_family = "wasm"))]
use super::{HttpClientStreaming, HttpStreaming};

/// A callback producing the default headers to attach to every request — the transport-level hook for
/// dynamic auth: it runs per request, so returning `authorization` from a token store applies (and
/// refreshes) the token everywhere without rebuilding clients. Per-request and per-call headers still
/// win over what it returns. Set with [`ReqwestClient::set_header_provider`] (native): the client
/// transport must be `Send + Sync` (the codec traits require it), so the provider is a Rust closure —
/// a wasm/browser client instead passes per-call headers to the generated `{method}(…, headers?)`.
pub type HeaderProvider = Arc<dyn Fn() -> HeaderMap + Send + Sync>;

// A shared, settable slot for the provider, so setting it on one handle is seen by every client
// cloned from the same transport. Empty on wasm (no `set_header_provider` there) but kept uniform so
// the transport type — and its `Send + Sync` — is identical across targets.
type ProviderSlot = Arc<RwLock<Option<HeaderProvider>>>;

/// An HTTP client transport backed by [`reqwest`].
///
/// Holds a base URL (scheme + authority, e.g. `http://localhost:3000`) that the per-call path
/// is appended to. Implements the [`Unary`] capability with a `http::Request` envelope and an
/// [`HttpResponse`] reply, so a generated controller client runs over it.
#[derive(Clone)]
pub struct ReqwestClient<W = (), I: ClientInterceptor = DefaultClientInterceptor> {
    client: reqwest::Client,
    base_url: String,
    /// The default-header provider (see [`HeaderProvider`]), shared across clones of the transport so
    /// it can be installed on the `Connection` and picked up by every client built from it.
    header_provider: ProviderSlot,
    /// The interceptor value, stored directly and carried through every generated client.
    interceptor: I,
    // Read only by the `WebsocketClient` delegate, which is native-only; on wasm the field is
    // carried (so `with_websocket`/`W` stay uniform across targets) but never read.
    #[cfg_attr(target_family = "wasm", allow(dead_code))]
    websocket: W,
}

impl ReqwestClient<(), DefaultClientInterceptor> {
    /// A client against `base_url` (e.g. `"http://localhost:3000"`) with a default reqwest client.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            client: default_client(),
            base_url: base_url.into(),
            header_provider: ProviderSlot::default(),
            interceptor: DefaultClientInterceptor::default(),
            websocket: (),
        }
    }

    /// A client against `base_url` reusing an existing [`reqwest::Client`] (shared pool, custom
    /// timeouts/TLS, …).
    pub fn with_client(client: reqwest::Client, base_url: impl Into<String>) -> Self {
        Self {
            client,
            base_url: base_url.into(),
            header_provider: ProviderSlot::default(),
            interceptor: DefaultClientInterceptor::default(),
            websocket: (),
        }
    }
}

impl<W, I: ClientInterceptor> ReqwestClient<W, I> {
    /// Attaches a websocket request/reply transport while keeping this HTTP backend.
    pub fn with_websocket<Ws>(self, websocket: Ws) -> ReqwestClient<Ws, I> {
        ReqwestClient {
            client: self.client,
            base_url: self.base_url,
            header_provider: self.header_provider,
            interceptor: self.interceptor,
            websocket,
        }
    }

    /// Replaces the interceptor type stored directly on this client.
    pub fn with_interceptor<J: ClientInterceptor>(self, interceptor: J) -> ReqwestClient<W, J> {
        ReqwestClient {
            client: self.client,
            base_url: self.base_url,
            header_provider: self.header_provider,
            interceptor,
            websocket: self.websocket,
        }
    }

    /// The interceptor stored on this transport.
    pub fn interceptor(&self) -> &I {
        &self.interceptor
    }

    /// Installs the [`HeaderProvider`] callback, replacing any previous one. It runs on every request
    /// (through this client and every client sharing the transport), so returning a fresh
    /// `authorization` header is the auth hook. A request's own headers (content type, per-call
    /// headers) still take precedence. Native-only — a wasm client passes per-call headers instead.
    #[cfg(not(target_family = "wasm"))]
    pub fn set_header_provider<F>(&self, provider: F)
    where
        F: Fn() -> HeaderMap + Send + Sync + 'static,
    {
        *self
            .header_provider
            .write()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(Arc::new(provider));
    }

    /// Merges the provider's default headers (if one is installed) under a request's own headers (the
    /// request's — content type and any per-call headers the generated method already folded in — win
    /// on a clash).
    fn merged_headers(&self, request_headers: &HeaderMap) -> HeaderMap {
        let mut merged = match &*self
            .header_provider
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
        {
            Some(provider) => provider(),
            None => HeaderMap::new(),
        };

        for (name, value) in request_headers {
            merged.insert(name.clone(), value.clone());
        }

        merged
    }

    fn prepare_request<E>(
        &self,
        mut parts: http::request::Parts,
    ) -> Result<http::request::Parts, ClientError<http::StatusCode, E>>
    where
        I: ClientInterceptor,
    {
        parts.uri = format!("{}{}", self.base_url, parts.uri)
            .parse::<Uri>()
            .map_err(|error| self.fail(ClientError::Encode(error.to_string())))?;
        parts.headers = self.merged_headers(&parts.headers);
        self.interceptor.on_request(&mut parts);
        Ok(parts)
    }

    fn response_parts(&self, status: http::StatusCode, headers: HeaderMap) -> http::response::Parts
    where
        I: ClientInterceptor,
    {
        let (mut parts, ()) = http::Response::new(()).into_parts();
        parts.status = status;
        parts.headers = headers;
        self.interceptor.on_response(&mut parts);
        parts
    }

    fn fail<E>(&self, error: ClientError<http::StatusCode, E>) -> ClientError<http::StatusCode, E>
    where
        I: ClientInterceptor,
    {
        self.interceptor.on_error(&error);
        error
    }
}

/// JSON is the body codec for the bytes; the body *wrapper* ([`HttpBody`]) already chose the
/// format and set the content type, so here we only forward its bytes.
impl<W, I, B> Encodes<B> for ReqwestClient<W, I>
where
    W: Send + Sync,
    I: ClientInterceptor + Send + Sync,
    B: HttpBody + Send,
{
    fn encode(&self, value: B) -> Result<Vec<u8>, CodecError> {
        value.encode()
    }
}

/// Responses are decoded as JSON by default.
impl<W, I, R> Decodes<R> for ReqwestClient<W, I>
where
    W: Send + Sync,
    I: ClientInterceptor + Send + Sync,
    R: DeserializeOwned,
{
    fn decode(&self, body: Vec<u8>) -> Result<R, CodecError> {
        serde_json::from_slice(&body).map_err(|e| CodecError::bad_input(e.to_string()))
    }
}

/// The raw-body escape hatch: an opaque handler return (`impl IntoResponse`, a raw `Response`) has no
/// typed decode, so its generated client method reads the whole response as raw bytes wrapped in
/// [`OctetStream`]. Coexists with the `DeserializeOwned` blanket above because `OctetStream` is a
/// local type that no upstream crate can implement `DeserializeOwned` for, so the two never overlap.
impl<W, I> Decodes<super::OctetStream> for ReqwestClient<W, I>
where
    W: Send + Sync,
    I: ClientInterceptor + Send + Sync,
{
    fn decode(&self, body: Vec<u8>) -> Result<super::OctetStream, CodecError> {
        Ok(super::OctetStream(body))
    }
}

/// The HTTP client's protocol status is the genuine [`http::StatusCode`].
impl<W, I> Transport for ReqwestClient<W, I>
where
    W: MaybeSend + MaybeSync,
    I: ClientInterceptor + MaybeSend + MaybeSync,
{
    type Status = http::StatusCode;
}

impl<W, I> Unary for ReqwestClient<W, I>
where
    W: MaybeSend + MaybeSync,
    I: ClientInterceptor + MaybeSend + MaybeSync,
{
    type Request<B> = Request<B>;
    type Response<R> = HttpResponse<R>;

    async fn unary<B, Resp, E>(
        &self,
        _path: &str,
        request: Request<B>,
    ) -> Result<HttpResponse<Resp>, ClientError<http::StatusCode, E>>
    where
        Self: Encodes<B> + Decodes<Resp>,
        B: MaybeSend,
        Resp: MaybeSend,
    {
        let (parts, body) = request.into_parts();
        let bytes = self
            .encode(body)
            .map_err(|error| self.fail(ClientError::Encode(error.to_string())))?;
        let parts = self.prepare_request(parts)?;

        let response = self
            .client
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers)
            .body(bytes)
            .send()
            .await
            .map_err(|error| self.fail(net_err(error)))?;

        let mut parts = self.response_parts(response.status(), response.headers().clone());
        let body_bytes = response
            .bytes()
            .await
            .map_err(|error| self.fail(net_err(error)))?
            .to_vec();

        if !parts.status.is_success() {
            if parts.status.is_redirection() {
                return Err(self.fail(super::redirect_error(
                    parts.status,
                    &parts.headers,
                    body_bytes,
                )));
            }

            return Err(self.fail(super::remote_error(parts.status, body_bytes).typed()));
        }

        let decoded = self
            .decode(body_bytes)
            .map_err(|error| self.fail(ClientError::Decode(error.to_string())))?;

        Ok(HttpResponse::new(
            parts.status,
            std::mem::take(&mut parts.headers),
            decoded,
        ))
    }
}

impl<W, I> super::HttpExchange for ReqwestClient<W, I>
where
    W: MaybeSend + MaybeSync,
    I: ClientInterceptor + MaybeSend + MaybeSync,
{
    async fn exchange<B>(
        &self,
        request: Request<B>,
    ) -> Result<HttpResponse<Vec<u8>>, ClientError<http::StatusCode>>
    where
        Self: Encodes<B>,
        B: MaybeSend,
    {
        let (parts, body) = request.into_parts();
        let bytes = self
            .encode(body)
            .map_err(|error| self.fail(ClientError::Encode(error.to_string())))?;
        let parts = self.prepare_request(parts)?;
        let response = self
            .client
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers)
            .body(bytes)
            .send()
            .await
            .map_err(|error| self.fail(net_err(error)))?;
        let mut parts = self.response_parts(response.status(), response.headers().clone());
        let body = response
            .bytes()
            .await
            .map_err(|error| self.fail(net_err(error)))?
            .to_vec();

        Ok(HttpResponse::new(
            parts.status,
            std::mem::take(&mut parts.headers),
            body,
        ))
    }

    fn decode_response<T>(&self, body: Vec<u8>) -> Result<T, ClientError<http::StatusCode>>
    where
        Self: Decodes<T>,
    {
        self.decode(body)
            .map_err(|error| self.fail(ClientError::Decode(error.to_string())))
    }

    fn fail_unexpected<E>(
        &self,
        response: HttpResponse<Vec<u8>>,
    ) -> ClientError<http::StatusCode, E> {
        self.fail(super::unexpected_response(response))
    }
}

#[cfg(not(target_family = "wasm"))]
fn default_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("default reqwest client configuration is valid")
}

#[cfg(target_family = "wasm")]
fn default_client() -> reqwest::Client {
    reqwest::Client::new()
}

// Keep the default browser transport wired into the target-relaxed client capabilities. This is a
// compile-time assertion: no wasm test runner is needed.
#[cfg(target_family = "wasm")]
const _: fn() = || {
    fn assert_client_capabilities<T: Transport + Unary>() {}

    assert_client_capabilities::<ReqwestClient>();
};

#[cfg(not(target_family = "wasm"))]
impl<W, I> HttpStreaming for ReqwestClient<W, I>
where
    W: Send + Sync,
    I: ClientInterceptor + Send + Sync,
{
    type ByteStream = BoxStream<'static, Result<Bytes, ClientError<http::StatusCode>>>;

    async fn open_stream<B>(
        &self,
        request: Request<B>,
    ) -> Result<Self::ByteStream, ClientError<http::StatusCode>>
    where
        Self: Encodes<B>,
        B: Send,
    {
        let (parts, body) = request.into_parts();
        let bytes = self
            .encode(body)
            .map_err(|error| self.fail(ClientError::Encode(error.to_string())))?;
        let parts = self.prepare_request(parts)?;

        let response = self
            .client
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers)
            .body(bytes)
            .send()
            .await
            .map_err(|error| self.fail(net_err(error)))?;
        let parts = self.response_parts(response.status(), response.headers().clone());

        // A non-success status is a pre-stream failure (the handler errored before streaming);
        // surface it as the outer `Err` rather than streaming an error body as items.
        if !parts.status.is_success() {
            if parts.status.is_redirection() {
                let body = response
                    .bytes()
                    .await
                    .map_err(|error| self.fail(net_err(error)))?
                    .to_vec();

                return Err(self.fail(super::redirect_error(parts.status, &parts.headers, body)));
            }

            let body = response
                .bytes()
                .await
                .map_err(|error| self.fail(net_err(error)))?
                .to_vec();

            return Err(self.fail(super::remote_error(parts.status, body)));
        }

        Ok(response
            .bytes_stream()
            .map(|chunk| chunk.map_err(net_err))
            .boxed())
    }
}

#[cfg(not(target_family = "wasm"))]
impl<W, I> HttpClientStreaming for ReqwestClient<W, I>
where
    W: Send + Sync,
    I: ClientInterceptor + Send + Sync,
{
    async fn send_stream<S, Resp, E>(
        &self,
        request: Request<S>,
    ) -> Result<HttpResponse<Resp>, ClientError<http::StatusCode, E>>
    where
        Self: Decodes<Resp>,
        S: Stream<Item = Result<Bytes, CodecError>> + Send + 'static,
        Resp: Send,
    {
        let (parts, body) = request.into_parts();
        let parts = self.prepare_request(parts)?;

        let response = self
            .client
            .request(parts.method, parts.uri.to_string())
            .headers(parts.headers)
            .body(reqwest::Body::wrap_stream(body))
            .send()
            .await
            .map_err(|error| self.fail(net_err(error)))?;

        // A client-streaming call returns a unary response. Preserve non-success statuses as
        // remote errors before decoding the success body.
        let mut parts = self.response_parts(response.status(), response.headers().clone());
        let body_bytes = response
            .bytes()
            .await
            .map_err(|error| self.fail(net_err(error)))?
            .to_vec();

        if !parts.status.is_success() {
            if parts.status.is_redirection() {
                return Err(self.fail(super::redirect_error(
                    parts.status,
                    &parts.headers,
                    body_bytes,
                )));
            }

            return Err(self.fail(super::remote_error(parts.status, body_bytes).typed()));
        }

        let decoded = self
            .decode(body_bytes)
            .map_err(|error| self.fail(ClientError::Decode(error.to_string())))?;

        Ok(HttpResponse::new(
            parts.status,
            std::mem::take(&mut parts.headers),
            decoded,
        ))
    }
}

#[cfg(all(feature = "ws", feature = "client", not(target_family = "wasm")))]
impl<W, I, P, Req, Resp> WebsocketClient<P, Req, Resp> for ReqwestClient<W, I>
where
    W: WebsocketClient<P, Req, Resp>,
    I: ClientInterceptor + Send + Sync,
    P: super::WebsocketClientProtocol,
    Req: Send,
    Resp: Send,
{
    async fn websocket_call(
        &self,
        destination: &str,
        payload: Req,
    ) -> Result<Resp, ClientError<P::Status>>
    where
        Req: Send,
        Resp: Send,
    {
        self.websocket.websocket_call(destination, payload).await
    }
}

/// Maps a reqwest network failure onto the transport arm of [`ClientError`] (status `S` and error
/// body `E` are inferred from the call site; the transport arm carries neither).
fn net_err<S, E>(error: reqwest::Error) -> ClientError<S, E> {
    ClientError::Transport(upwell_client::TransportError::Io(std::io::Error::other(
        error.to_string(),
    )))
}
