//! An in-memory transport that generated clients call the operations of a spec over.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Mutex, MutexGuard};

use upwell_client::{ClientError, CodecError, Decodes, Encodes, Transport, Unary};

use super::message::TestMessage;

#[cfg(test)]
mod tests;

/// The client transport of the test protocol. It has no wire format and calls no implementation:
/// it keeps what a client sent and answers with the replies a test queued, in order.
///
/// A request and a response are the values themselves. The body its [`Encodes`] gives is only the
/// ticket under which the value is held until [`Decodes`] takes it.
#[derive(Default)]
pub struct TestTransport {
    wire: Mutex<Wire>,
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
        let message = self
            .wire()
            .release(&body)
            .ok_or_else(|| CodecError::bad_input("no value is held under this ticket"))?;

        message
            .take()
            .map_err(|error| CodecError::bad_input(error.to_string()))
    }
}

impl Transport for TestTransport {
    type Status = Infallible;
}

impl Unary for TestTransport {
    type Request<B> = B;
    type Response<R> = R;

    async fn unary<B, Resp, E>(
        &self,
        path: &str,
        request: B,
    ) -> Result<Resp, ClientError<Infallible, E>>
    where
        Self: Encodes<B> + Decodes<Resp>,
        B: Send,
        Resp: Send,
    {
        let body = self
            .encode(request)
            .map_err(|error| ClientError::Encode(error.to_string()))?;
        let reply = self
            .exchange(path, &body)
            .ok_or(ClientError::ConnectionClosed)?;

        self.decode(reply)
            .map_err(|error| ClientError::Decode(error.to_string()))
    }
}
