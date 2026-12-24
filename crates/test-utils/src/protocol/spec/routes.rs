//! What a spec registers: one route per operation.

use std::pin::Pin;

use super::call::TestSpecCall;
use super::message::{TestAnswer, TestMessage, UnexpectedMessage};

/// What a route returns: the operation's answer, once it is called.
pub type TestReply<'a> =
    Pin<Box<dyn Future<Output = Result<TestAnswer, UnexpectedMessage>> + Send + 'a>>;

/// Calls one operation of the implementation `T` with the parameters in a message, a tuple.
pub type TestOpCall<T> = for<'a> fn(&'a T, &'a mut TestSpecCall, TestMessage) -> TestReply<'a>;

/// The registration of a spec for the implementation `T`: the routes of its operations.
pub type TestRoutes<T> = &'static [TestOpRoute<T>];

/// The route of one operation of a spec, for the implementation `T`.
pub struct TestOpRoute<T> {
    name: &'static str,
    path: &'static str,
    call: TestOpCall<T>,
}

impl<T> TestOpRoute<T> {
    /// The route of the operation `name`, called through `call`. Clients call it at its name.
    pub const fn new(name: &'static str, call: TestOpCall<T>) -> Self {
        Self {
            name,
            path: name,
            call,
        }
    }

    /// Sets the path clients call the operation at.
    #[must_use]
    pub const fn at(mut self, path: &'static str) -> Self {
        self.path = path;
        self
    }

    /// The operation's name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The path clients call the operation at.
    pub fn path(&self) -> &'static str {
        self.path
    }

    /// Calls the operation on `spec` with the tuple of its parameters in `input`, inside the
    /// invocation context of `cx`.
    ///
    /// # Errors
    ///
    /// When `input` is not the tuple of the operation's parameters.
    pub async fn answer(
        &self,
        spec: &T,
        cx: &mut TestSpecCall,
        input: TestMessage,
    ) -> Result<TestAnswer, UnexpectedMessage> {
        let invocation = cx.invocation();
        let reply = (self.call)(spec, cx, input);

        invocation.enter(reply).await
    }

    /// Calls the operation on `spec` with `input`, the tuple of its parameters, and returns its
    /// result. An operation that cannot fail has the error `Infallible`.
    ///
    /// # Errors
    ///
    /// When `input` is not the tuple of the operation's parameters, or the operation answers
    /// with another type.
    pub async fn call<I, O, E>(
        &self,
        spec: &T,
        cx: &mut TestSpecCall,
        input: I,
    ) -> Result<Result<O, E>, UnexpectedMessage>
    where
        I: Send + 'static,
        O: 'static,
        E: 'static,
    {
        match self.answer(spec, cx, TestMessage::new(input)).await? {
            Ok(output) => output.take().map(Ok),
            Err(error) => error.take().map(Err),
        }
    }
}
