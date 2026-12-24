//! The values that travel between a caller and a route.

use std::any::{self, Any};
use std::error::Error;
use std::fmt;

/// A request or response of the test protocol: the value itself, with its type erased.
pub struct TestMessage(Box<dyn Any + Send>);

/// The answer of an operation: the message of its output, or the message of its error.
pub type TestAnswer = Result<TestMessage, TestMessage>;

/// A [`TestMessage`] did not hold the type its receiver expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct UnexpectedMessage {
    expected: &'static str,
}

impl TestMessage {
    /// A message that carries `value`.
    pub fn new<T: Send + 'static>(value: T) -> Self {
        Self(Box::new(value))
    }

    /// The answer that carries the output or the error of `result`.
    pub fn answer<O, E>(result: Result<O, E>) -> TestAnswer
    where
        O: Send + 'static,
        E: Send + 'static,
    {
        result.map(Self::new).map_err(Self::new)
    }

    /// The value, as the type it was sent as.
    ///
    /// # Errors
    ///
    /// When the message carries another type than `T`.
    pub fn take<T: 'static>(self) -> Result<T, UnexpectedMessage> {
        match self.0.downcast() {
            Ok(value) => Ok(*value),
            Err(_) => Err(UnexpectedMessage {
                expected: any::type_name::<T>(),
            }),
        }
    }
}

impl fmt::Display for UnexpectedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the message is not a `{}`", self.expected)
    }
}

impl Error for UnexpectedMessage {}
