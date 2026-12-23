//! What a spec registers: one route per operation.

use std::pin::Pin;

use super::call::TestSpecCall;
use super::message::{TestMessage, UnexpectedMessage};

/// The answer of a route: the operation's `Result` as a message.
pub type TestReply<'a> =
    Pin<Box<dyn Future<Output = Result<TestMessage, UnexpectedMessage>> + Send + 'a>>;

/// Calls one operation of the implementation `T` with the parameters in a message, a tuple.
pub type TestOpCall<T> = for<'a> fn(&'a T, &'a mut TestSpecCall, TestMessage) -> TestReply<'a>;

/// The registration of a spec for the implementation `T`: the routes of its operations.
pub type TestRoutes<T> = &'static [TestOpRoute<T>];

/// The route of one operation of a spec, for the implementation `T`.
pub struct TestOpRoute<T> {
    name: &'static str,
    call: TestOpCall<T>,
}

impl<T> TestOpRoute<T> {
    /// The route of the operation `name`, called through `call`.
    pub const fn new(name: &'static str, call: TestOpCall<T>) -> Self {
        Self { name, call }
    }

    /// The operation's name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Calls the operation on `spec` with `input`, the tuple of its parameters, and returns its
    /// result. An operation that cannot fail has the error `Infallible`.
    ///
    /// # Errors
    ///
    /// When `input` is not the tuple of the operation's parameters, or the operation does not
    /// return `Result<O, E>`.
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
        (self.call)(spec, cx, TestMessage::new(input)).await?.take()
    }
}
