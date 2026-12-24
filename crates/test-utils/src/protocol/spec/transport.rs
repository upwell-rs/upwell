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

    /// Keeps the request behind `ticket` as sent to `path`, and returns the ticket of the next
    /// reply. Without a queued reply there is none.
    fn exchange(&self, path: &str, ticket: &[u8]) -> Option<Vec<u8>> {
        let mut wire = self.wire();
        let request = wire.release(ticket)?;
        let reply = wire.replies.pop_front();

        wire.sent.push_back((path.to_owned(), request));

        reply.map(|reply| wire.hold(reply))
    }

    /// Hands the request behind `ticket` to `server` and returns the ticket of its answer.
    async fn dispatch<E>(
        &self,
        server: &dyn Dispatch,
        path: &str,
        ticket: &[u8],
    ) -> Result<Vec<u8>, ClientError<(), E>> {
        let request = self
            .release(ticket)
            .map_err(|error| ClientError::Encode(error.to_string()))?;
        let answer = server
            .dispatch(path, request)
            .await
            .map_err(TransportError::other)?;

        match answer {
            Ok(output) => Ok(self.wire().hold(output)),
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

    /// Keeps `request` as sent to `path` by a streaming call, which only a transport that calls no
    /// implementation carries.
    pub(super) fn keep_streamed<E>(
        &self,
        path: &str,
        request: TestMessage,
    ) -> Result<(), ClientError<(), E>> {
        if self.server.is_some() {
            let error = TestDispatchError::Streaming(path.to_owned());

            return Err(TransportError::other(error).into());
        }

        self.wire().sent.push_back((path.to_owned(), request));

        Ok(())
    }

    /// Takes the next queued reply.
    pub(super) fn next_reply(&self) -> Option<TestMessage> {
        self.wire().replies.pop_front()
    }

    /// Takes every reply queued so far.
    pub(super) fn queued_replies(&self) -> VecDeque<TestMessage> {
        std::mem::take(&mut self.wire().replies)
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
        let body = self
            .encode(request)
            .map_err(|error| ClientError::Encode(error.to_string()))?;
        let reply = match &self.server {
            Some(server) => self.dispatch(server.as_ref(), path, &body).await?,
            None => self
                .exchange(path, &body)
                .ok_or(ClientError::ConnectionClosed)?,
        };

        self.decode(reply)
            .map_err(|error| ClientError::Decode(error.to_string()))
    }
}
