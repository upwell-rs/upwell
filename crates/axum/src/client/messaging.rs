//! The protocol-generic pub/sub client capabilities: point-to-point *messages* and topic
//! *subscription*.
//!
//! Two message capabilities back the generated `#[message]` controller-client methods:
//! [`MessageSend<P>`] (fire-and-forget) and [`MessageRequest<P>`] (send-and-await-a-reply). The
//! topic capability [`TopicSubscribe<P>`] backs the `#[topics]` `subscribe_*` client — a *durable*
//! [`Subscription`] stream keyed by a client-chosen id, unlike the request/reply
//! [`WebsocketClientProtocol`](crate::client::WebsocketClientProtocol) (one reply per request). A
//! transport (STOMP's [`StompClientTransport`](crate::client::StompClientTransport), or another
//! protocol's) implements them for its protocol tag. They live behind `feature = "ws"` (not
//! `stomp`), so a non-STOMP protocol's client reuses them.

use std::marker::PhantomData;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures::Stream;
use upwell_client::ClientError;
use upwell_client::CodecError;

use crate::messaging::MessagingClientProtocol;

/// A client-chosen subscription id (the routing key for a durable inbound-message stream).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SubscriptionId(pub String);

/// A client-chosen receipt id (the routing key for a terminal receipt).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptId(pub String);

/// A transport that can send one typed payload to a destination (fire-and-forget) over protocol `P`.
/// The generated `send_<name>()` client methods bind on this.
pub trait MessageSend<P: MessagingClientProtocol>: Send + Sync {
    /// Writes a send frame carrying `body` to `destination`. The body is already encoded (by the
    /// generated method's codec), so the transport is codec-agnostic — it ships the protocol body.
    /// Takes `&str` (not `&'static str`) so a templated destination works too.
    fn send(
        &self,
        destination: &str,
        body: P::Body,
    ) -> impl std::future::Future<Output = Result<(), ClientError<P::Status>>> + Send;
}

/// A transport that can send one typed payload to a destination and await a correlated typed reply
/// over protocol `P` — the point-to-point request/response companion to [`MessageSend`]. The
/// generated `<name>()` client methods for a non-unit-returning `#[message]` handler bind on this.
pub trait MessageRequest<P: MessagingClientProtocol>: Send + Sync {
    /// Sends `body` to `destination` and resolves with the raw reply body. The request body is
    /// already encoded and the reply is decoded by the generated method's codec, so the transport is
    /// codec-agnostic. Takes `&str` so a templated destination works too.
    fn request(
        &self,
        destination: &str,
        body: P::Body,
    ) -> impl std::future::Future<Output = Result<P::Body, ClientError<P::Status>>> + Send;
}

/// A transport that can subscribe to a destination and yield a decoded stream of messages over
/// protocol `P`. The generated `subscribe_<topic>()` client methods bind on this; `decode` is the
/// topic set's codec.
pub trait TopicSubscribe<P: MessagingClientProtocol>: Send + Sync {
    /// Registers a subscription and returns a [`Subscription`] streaming decoded messages. Takes
    /// `&str` so a templated topic's runtime-rendered destination works too.
    fn subscribe<M>(
        &self,
        destination: &str,
        decode: fn(P::Body) -> Result<M, CodecError>,
    ) -> impl std::future::Future<Output = Result<Subscription<P, Self, M>, ClientError<P::Status>>> + Send
    where
        Self: Sized + Clone,
        M: Send + 'static;

    /// Deregisters a subscription (best-effort); called by [`Subscription`]'s `Drop`.
    fn unsubscribe(&self, id: SubscriptionId);
}

/// A live subscription: a [`Stream`] of decoded topic messages that deregisters on drop. Returned by
/// every generated `subscribe_<topic>()` method, typed to the topic's message and protocol `P`.
pub struct Subscription<P: MessagingClientProtocol, C: TopicSubscribe<P>, M> {
    id: SubscriptionId,
    items: tokio::sync::mpsc::Receiver<P::Body>,
    decode: fn(P::Body) -> Result<M, CodecError>,
    transport: C,
    _marker: PhantomData<fn() -> M>,
}

impl<P: MessagingClientProtocol, C: TopicSubscribe<P>, M> Subscription<P, C, M> {
    /// Assembles a subscription handle. Called by the transport once the subscribe is registered.
    // Constructed only by a wired transport (`tungstenite`-backed today); dead in a client build
    // that compiles the generic capability traits without any transport.
    #[cfg_attr(not(feature = "tungstenite"), allow(dead_code))]
    pub fn new(
        id: SubscriptionId,
        items: tokio::sync::mpsc::Receiver<P::Body>,
        decode: fn(P::Body) -> Result<M, CodecError>,
        transport: C,
    ) -> Self {
        Self {
            id,
            items,
            decode,
            transport,
            _marker: PhantomData,
        }
    }

    /// The subscription id the broker delivers on.
    pub fn id(&self) -> &SubscriptionId {
        &self.id
    }
}

impl<P, C, M> Stream for Subscription<P, C, M>
where
    P: MessagingClientProtocol,
    C: TopicSubscribe<P> + Unpin,
    M: Unpin,
{
    type Item = Result<M, ClientError<P::Status>>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();

        match this.items.poll_recv(cx) {
            Poll::Ready(Some(body)) => {
                let decoded = (this.decode)(body).map_err(|e| ClientError::Decode(e.to_string()));

                Poll::Ready(Some(decoded))
            }

            Poll::Ready(None) => Poll::Ready(None),

            Poll::Pending => Poll::Pending,
        }
    }
}

impl<P: MessagingClientProtocol, C: TopicSubscribe<P>, M> Drop for Subscription<P, C, M> {
    fn drop(&mut self) {
        self.transport.unsubscribe(self.id.clone());
    }
}

/// The always-closed `()` transport: lets a generated client type-check without a wired transport
/// (mirrors the `()` impls for the request/reply websocket client).
impl<P: MessagingClientProtocol> MessageSend<P> for () {
    async fn send(&self, _: &str, _: P::Body) -> Result<(), ClientError<P::Status>> {
        Err(ClientError::Transport(
            upwell_client::TransportError::Closed,
        ))
    }
}

impl<P: MessagingClientProtocol> MessageRequest<P> for () {
    async fn request(&self, _: &str, _: P::Body) -> Result<P::Body, ClientError<P::Status>> {
        Err(ClientError::Transport(
            upwell_client::TransportError::Closed,
        ))
    }
}

impl<P: MessagingClientProtocol> TopicSubscribe<P> for () {
    async fn subscribe<M>(
        &self,
        _: &str,
        _: fn(P::Body) -> Result<M, CodecError>,
    ) -> Result<Subscription<P, Self, M>, ClientError<P::Status>>
    where
        M: Send + 'static,
    {
        Err(ClientError::Transport(
            upwell_client::TransportError::Closed,
        ))
    }

    fn unsubscribe(&self, _: SubscriptionId) {}
}

// The wasm/JS subscription bridge (the protocol-agnostic `TopicWasmClient` seam, the `pump`, and the
// `TopicSubscription` handle). wasm-only; the generated `subscribe_*`/message bindings and the
// `#[topics]` macro name them.
#[cfg(all(target_family = "wasm", feature = "tungstenite"))]
mod wasm;

#[cfg(all(target_family = "wasm", feature = "tungstenite"))]
pub use wasm::{TopicSubscription, TopicWasmClient, pump};
