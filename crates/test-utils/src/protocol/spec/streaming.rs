//! The streaming calls of the test protocol's transport, over in-memory streams.

use std::collections::VecDeque;
use std::marker::PhantomData;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures::{Stream, StreamExt as _, TryStreamExt as _, stream};
use upwell_client::{
    BidiStreaming, ClientError, ClientStreaming, Decodes, Encodes, ServerStreaming, StreamArg,
};

use super::message::TestMessage;
use super::transport::TestTransport;

#[cfg(test)]
mod tests;

/// The responses of a streaming call: the replies that were queued when it was made.
#[must_use = "streams do nothing unless polled"]
pub struct TestResponses<Resp, E> {
    /// Decodes the replies. It is not the transport of the call, which the stream may outlive.
    codec: TestTransport,
    replies: VecDeque<TestMessage>,
    response: PhantomData<fn() -> Result<Resp, E>>,
}

/// A stream of the requests `items`.
#[must_use]
pub fn streamed<I>(items: I) -> StreamArg<I::Item>
where
    I: IntoIterator<IntoIter: Send + 'static>,
{
    stream::iter(items).into()
}

impl<Resp, E> TestResponses<Resp, E> {
    fn new(replies: VecDeque<TestMessage>) -> Self {
        Self {
            codec: TestTransport::new(),
            replies,
            response: PhantomData,
        }
    }

    /// Every response up to the end of the stream.
    ///
    /// # Errors
    ///
    /// The first error in the stream.
    pub async fn all(self) -> Result<Vec<Resp>, ClientError<(), E>>
    where
        TestTransport: Decodes<Resp>,
    {
        self.try_collect().await
    }
}

impl<Resp, E> Stream for TestResponses<Resp, E>
where
    TestTransport: Decodes<Resp>,
{
    type Item = Result<Resp, ClientError<(), E>>;

    fn poll_next(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let reply = self.replies.pop_front();

        Poll::Ready(reply.map(|reply| self.codec.value(reply)))
    }
}

impl TestTransport {
    /// Reads `requests` to their end, keeps them as sent to `path` and gives what `take` takes of
    /// the queued replies.
    async fn send_streamed<Req, T, E>(
        &self,
        path: &str,
        requests: StreamArg<Req>,
        take: fn(&mut VecDeque<TestMessage>) -> T,
    ) -> Result<T, ClientError<(), E>>
    where
        Req: Send + 'static,
    {
        let requests: Vec<Req> = requests.into_inner().collect().await;

        self.exchange_streamed(path, TestMessage::new(requests), take)
    }
}

impl ServerStreaming for TestTransport {
    type Responses<Resp, E>
        = TestResponses<Resp, E>
    where
        Self: Decodes<Resp>;

    async fn server_stream<Req, Resp, E>(
        &self,
        path: &str,
        request: Req,
    ) -> Result<TestResponses<Resp, E>, ClientError<(), E>>
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send,
        Resp: Send,
    {
        let request = self.message(request)?;
        let replies = self.exchange_streamed(path, request, std::mem::take)?;

        Ok(TestResponses::new(replies))
    }
}

impl ClientStreaming for TestTransport {
    async fn client_stream<Req, Resp, E, I>(
        &self,
        path: &str,
        requests: I,
    ) -> Result<Resp, ClientError<(), E>>
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send + 'static,
        Resp: Send,
        I: Into<StreamArg<Req>> + Send,
    {
        self.send_streamed(path, requests.into(), VecDeque::pop_front)
            .await?
            .ok_or(ClientError::ConnectionClosed)
            .and_then(|reply| self.value(reply))
    }
}

impl BidiStreaming for TestTransport {
    type Responses<Resp, E>
        = TestResponses<Resp, E>
    where
        Self: Decodes<Resp>;

    async fn bidi_stream<Req, Resp, E, I>(
        &self,
        path: &str,
        requests: I,
    ) -> Result<TestResponses<Resp, E>, ClientError<(), E>>
    where
        Self: Encodes<Req> + Decodes<Resp>,
        Req: Send + 'static,
        Resp: Send,
        I: Into<StreamArg<Req>> + Send,
    {
        let replies = self
            .send_streamed(path, requests.into(), std::mem::take)
            .await?;

        Ok(TestResponses::new(replies))
    }
}
