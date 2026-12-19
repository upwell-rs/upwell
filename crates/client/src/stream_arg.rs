//! The boxed input stream a streaming-request capability accepts.

use futures::Stream;

/// A boxed input stream a streaming-request capability accepts. Build one from any `Stream`
/// with `.into()` (or [`new`](Self::new)).
///
/// It deliberately does **not** implement `Stream` itself — that would collide with the
/// blanket `From<S: Stream>` against the reflexive `From<T> for T` — so capability methods
/// accept `impl Into<StreamArg>` and call [`into_inner`](Self::into_inner) to recover it.
pub struct StreamArg<T> {
    inner: std::pin::Pin<Box<dyn Stream<Item = T> + Send>>,
}

impl<T> StreamArg<T> {
    pub fn new<S>(stream: S) -> Self
    where
        S: Stream<Item = T> + Send + 'static,
    {
        Self {
            inner: Box::pin(stream),
        }
    }

    /// The boxed stream, ready to drive (it is itself a `Stream`).
    pub fn into_inner(self) -> std::pin::Pin<Box<dyn Stream<Item = T> + Send>> {
        self.inner
    }
}

impl<T, S> From<S> for StreamArg<T>
where
    S: Stream<Item = T> + Send + 'static,
{
    fn from(stream: S) -> Self {
        Self::new(stream)
    }
}
