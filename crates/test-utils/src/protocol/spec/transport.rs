//! An in-memory transport that generated clients call the operations of a spec over.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use upwell_client::{
    ClientError, CodecError, Decodes, Encodes, ErrorBody, Transport, TransportError, Unary,
};

use super::dispatch::{Dispatch, SpecServer, TestDispatchError};
use super::message::TestMessage;
use crate::protocol::TestSession;

#[cfg(test)]
mod tests;

/// The client transport of the test protocol. It has no wire format.
///
/// One made with [`new`](Self::new) keeps what a client sent and answers with the replies a test
/// queued, in order. One made with [`serving`](Self::serving) calls an implementation instead: it
/// neither keeps requests nor reads queued replies, and an operation's error is
/// [`ClientError::Remote`], whose body the transport decodes.
///
/// A streaming call takes every reply queued so far as its responses, and keeps a stream of
/// requests as one `Vec` of them. No implementation is called with one: over a serving transport it
/// fails with [`TestDispatchError::Streaming`].
///
/// A request and a response are the values themselves. The body its [`Encodes`] gives is only the
/// ticket under which the value is held until [`Decodes`] takes it.
#[derive(Default)]
pub struct TestTransport {
    wire: Mutex<Wire>,
    server: Option<Box<dyn Dispatch>>,
}

/// The values a [`TestTransport`] holds.
#[derive(Default)]
struct Wire {
    held: Vec<Option<TestMessage>>,
    sent: VecDeque<(String, TestMessage)>,
    replies: VecDeque<TestMessage>,
}

impl TestTransport {
    /// A transport with no reply queued.
    pub fn new() -> Self {
        Self::default()
    }

    /// A transport that calls the operations of every spec `T` is registered for in
    /// [`SPEC_IMPLS`](super::SPEC_IMPLS), on `implementation`. Each call runs in a request scope of
    /// its own on `session`.
    ///
    /// A call that gets no answer is a [`ClientError::Transport`] whose source is a
    /// [`TestDispatchError`](super::TestDispatchError).
    ///
    /// # Panics
    ///
    /// In a build with the `tooling` feature, when `T` is registered for a spec and not for one it
    /// extends.
    pub fn serving<T>(implementation: Arc<T>, session: TestSession) -> Self
    where
        T: Send + Sync + 'static,
    {
        Self {
            wire: Mutex::default(),
            server: Some(Box::new(SpecServer::new(implementation, session))),
        }
    }

    /// Queues `reply` as the answer to a later call.
    pub fn reply<R: Send + 'static>(&self, reply: R) {
        self.wire().replies.push_back(TestMessage::new(reply));
    }

    /// The path and request of the oldest call that was not taken yet.
    pub fn take_sent(&self) -> Option<(String, TestMessage)> {
        self.wire().sent.pop_front()
    }

    /// [`take_sent`](Self::take_sent) for a test that knows the request is an `R`.
    ///
    /// # Panics
    ///
    /// When the request of that call is not an `R`.
    pub fn take_sent_as<R: 'static>(&self) -> Option<(String, R)> {
        self.take_sent()
            .map(|(path, request)| (path, request.take().expect("the request has this type")))
    }

    /// Hands `request` to `server` and returns its answer.
    async fn dispatch<E>(
        &self,
        server: &dyn Dispatch,
        path: &str,
        request: TestMessage,
    ) -> Result<TestMessage, ClientError<(), E>> {
        let answer = server
            .dispatch(path, request)
            .await
            .map_err(TransportError::other)?;

        match answer {
            Ok(output) => Ok(output),
            Err(error) => {
                let body = self.wire().hold(error);

                Err(ClientError::Remote(ErrorBody::new((), body)))
            }
        }
    }

    /// The message held under `ticket`, which is then no longer held.
    fn release(&self, ticket: &[u8]) -> Result<TestMessage, CodecError> {
        self.wire()
            .release(ticket)
            .ok_or_else(|| CodecError::bad_input("no value is held under this ticket"))
    }

    /// Keeps `request` as sent to `path` by a streaming call and gives what `take` takes of the
    /// queued replies, both under one lock. Only a transport that calls no implementation carries
    /// such a call.
    pub(super) fn exchange_streamed<T, E>(
        &self,
        path: &str,
        request: TestMessage,
        take: fn(&mut VecDeque<TestMessage>) -> T,
    ) -> Result<T, ClientError<(), E>> {
        if self.server.is_some() {
            let error = TestDispatchError::Streaming(path.to_owned());

            return Err(TransportError::other(error).into());
        }

        Ok(self.wire().exchange(path, request, take))
    }

    /// The message that carries `value`.
    pub(super) fn message<T, E>(&self, value: T) -> Result<TestMessage, ClientError<(), E>>
    where
        Self: Encodes<T>,
    {
        self.encode(value)
            .and_then(|ticket| self.release(&ticket))
            .map_err(|error| ClientError::Encode(error.to_string()))
    }

    /// The value that `message` carries.
    pub(super) fn value<T, E>(&self, message: TestMessage) -> Result<T, ClientError<(), E>>
    where
        Self: Decodes<T>,
    {
        let ticket = self.wire().hold(message);

        self.decode(ticket)
            .map_err(|error| ClientError::Decode(error.to_string()))
    }

    fn wire(&self) -> MutexGuard<'_, Wire> {
        self.wire.lock().expect("no holder of the wire panics")
    }
}

impl Wire {
    /// Keeps `request` as sent to `path` and gives what `take` takes of the queued replies.
    fn exchange<T>(
        &mut self,
        path: &str,
        request: TestMessage,
        take: fn(&mut VecDeque<TestMessage>) -> T,
    ) -> T {
        self.sent.push_back((path.to_owned(), request));

        take(&mut self.replies)
    }

    /// Holds `message` and returns its ticket.
    fn hold(&mut self, message: TestMessage) -> Vec<u8> {
        let ticket = self.held.len().to_le_bytes().to_vec();

        self.held.push(Some(message));

        ticket
    }

    /// The message held under `ticket`, which is then no longer held.
    fn release(&mut self, ticket: &[u8]) -> Option<TestMessage> {
        let index = usize::from_le_bytes(ticket.try_into().ok()?);

        self.held.get_mut(index)?.take()
    }
}

impl<T: Send + 'static> Encodes<T> for TestTransport {
    fn encode(&self, value: T) -> Result<Vec<u8>, CodecError> {
        Ok(self.wire().hold(TestMessage::new(value)))
    }
}

impl<T: 'static> Decodes<T> for TestTransport {
    fn decode(&self, body: Vec<u8>) -> Result<T, CodecError> {
        self.release(&body)?
            .take()
            .map_err(|error| CodecError::bad_input(error.to_string()))
    }
}

impl Transport for TestTransport {
    type Status = ();
}

impl Unary for TestTransport {
    type Request<B> = B;
    type Response<R> = R;

    async fn unary<B, Resp, E>(&self, path: &str, request: B) -> Result<Resp, ClientError<(), E>>
    where
        Self: Encodes<B> + Decodes<Resp>,
        B: Send,
        Resp: Send,
    {
        let request = self.message(request)?;
        let reply = match &self.server {
            Some(server) => self.dispatch(server.as_ref(), path, request).await?,
            None => self
                .wire()
                .exchange(path, request, VecDeque::pop_front)
                .ok_or(ClientError::ConnectionClosed)?,
        };

        self.value(reply)
    }
}
