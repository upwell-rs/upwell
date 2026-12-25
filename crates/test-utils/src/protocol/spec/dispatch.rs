//! The server half of a transport: calls that reach a registered implementation.

use std::any::TypeId;
use std::error::Error;
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;

use upwell_di::catalog;

use super::call::TestSpecCall;
use super::message::{TestAnswer, TestMessage, UnexpectedMessage};
use super::registry;
use super::routes::TestOpRoute;
use crate::protocol::TestSession;

#[cfg(test)]
mod tests;

/// A call to an implementation that got no answer. The client sees it as the source of its
/// [`TransportError`](upwell_client::TransportError).
#[derive(Debug)]
#[non_exhaustive]
#[must_use]
pub enum TestDispatchError {
    /// The type implements no registered spec with an operation at this path.
    UnknownPath(String),
    /// More than one operation of the specs the type implements has this path, as when two specs
    /// have traits of the same name.
    AmbiguousPath(String),
    /// The call's request scope did not open.
    Scope(upwell_app::Error),
    /// A context parameter of the operation did not resolve, so the operation did not run.
    Context(upwell_app::Error),
    /// The request does not hold the operation's parameters.
    Request(UnexpectedMessage),
    /// The operation at this path was called with a stream of requests or for a stream of responses,
    /// but an implementation answers only unary calls.
    Streaming(String),
}

/// The answer to one call, once it is there.
pub(super) type Dispatched<'a> =
    Pin<Box<dyn Future<Output = Result<TestAnswer, TestDispatchError>> + Send + 'a>>;

/// Something that answers the calls of a transport.
pub(super) trait Dispatch: Send + Sync {
    /// Calls the operation at `path` with the tuple of its parameters in `request`.
    fn dispatch<'a>(&'a self, path: &'a str, request: TestMessage) -> Dispatched<'a>;
}

/// The registered specs of one implementation, called on one connection.
pub(super) struct SpecServer<T> {
    implementation: Arc<T>,
    session: TestSession,
}

impl<T: 'static> SpecServer<T> {
    /// A server of every spec `T` is registered for.
    ///
    /// # Panics
    ///
    /// When `T` is registered for a spec and not for one it extends, which the catalog says only in
    /// a build with the `tooling` feature.
    pub(super) fn new(implementation: Arc<T>, session: TestSession) -> Self {
        let subject = TypeId::of::<T>();
        let missing = catalog::missing_extended_impls()
            .into_iter()
            .find(|missing| missing.subject.type_id == subject);

        if let Some(missing) = missing {
            panic!("{missing}");
        }

        Self {
            implementation,
            session,
        }
    }
}

impl<T: Send + Sync + 'static> Dispatch for SpecServer<T> {
    fn dispatch<'a>(&'a self, path: &'a str, request: TestMessage) -> Dispatched<'a> {
        Box::pin(async move {
            let route = only_route::<T>(path)?;
            let mut cx = TestSpecCall::open(&self.session)
                .await
                .map_err(TestDispatchError::Scope)?;
            let mut refused = cx.refused();
            let answered = route.answer(&self.implementation, &mut cx, request);
            let answer = tokio::select! {
                biased;

                answer = answered => answer,
                Ok(error) = &mut refused => return Err(TestDispatchError::Context(error)),
            };

            match refused.try_recv() {
                Ok(error) => Err(TestDispatchError::Context(error)),
                Err(_) => answer.map_err(TestDispatchError::Request),
            }
        })
    }
}

/// The one route at `path` of the specs that `T` implements.
fn only_route<T: 'static>(path: &str) -> Result<&'static TestOpRoute<T>, TestDispatchError> {
    let mut routes = registry::routes_at::<T>(path);
    let route = routes
        .next()
        .ok_or_else(|| TestDispatchError::UnknownPath(path.to_owned()))?;

    match routes.next() {
        Some(_) => Err(TestDispatchError::AmbiguousPath(path.to_owned())),
        None => Ok(route),
    }
}

impl fmt::Display for TestDispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPath(path) => write!(f, "no operation is registered at `{path}`"),
            Self::AmbiguousPath(path) => {
                write!(f, "more than one operation is registered at `{path}`")
            }
            Self::Scope(_) => f.write_str("the scope of the call did not open"),
            Self::Context(_) => f.write_str("a context parameter of the operation did not resolve"),
            Self::Request(_) => f.write_str("the request does not fit the operation"),
            Self::Streaming(path) => {
                write!(
                    f,
                    "`{path}` was called as a stream, but is served as a unary operation"
                )
            }
        }
    }
}

impl Error for TestDispatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::UnknownPath(_) | Self::AmbiguousPath(_) | Self::Streaming(_) => None,
            Self::Scope(error) | Self::Context(error) => Some(error),
            Self::Request(error) => Some(error),
        }
    }
}
