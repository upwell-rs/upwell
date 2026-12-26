//! The server half of a transport: calls that reach a registered implementation.

use std::any::{TypeId, type_name};
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use upwell_core::TypeDescriptor;
use upwell_di::catalog;

use super::call::TestSpecCall;
use super::message::{TestAnswer, TestMessage, UnexpectedMessage};
use super::registry;
use super::routes::{TestOpRoute, TestReply};
use super::transport::TestTransport;
use crate::protocol::TestSession;

#[cfg(test)]
mod tests;

/// A call to an implementation that got no answer. The client sees it as the source of its
/// [`TransportError`](upwell_client::TransportError).
#[derive(Debug)]
#[non_exhaustive]
#[must_use]
pub enum TestDispatchError {
    /// No served implementation has an operation at this path.
    UnknownPath(String),
    /// More than one operation has this path, as when two specs with an operation of the same name
    /// are served at one address.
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

/// A test server of specs: registered implementations, called on one connection.
///
/// A clone is another handle to the same connection, so each client can own a
/// [`transport`](Self::transport) to one server.
#[derive(Clone)]
pub struct TestSpecServer {
    session: Arc<TestSession>,
    subjects: Vec<TypeId>,
    endpoints: Vec<Endpoint>,
}

/// An operation of a served implementation, and the path clients call it at.
#[derive(Clone)]
struct Endpoint {
    path: String,
    operation: Arc<dyn Answer>,
}

/// An operation of a served implementation, with its type erased.
trait Answer: Send + Sync {
    /// Calls the operation with the tuple of its parameters in `request`.
    fn answer<'a>(&'a self, cx: &'a mut TestSpecCall, request: TestMessage) -> TestReply<'a>;
}

/// The route of an operation and the implementation it calls.
struct Served<T: 'static> {
    route: &'static TestOpRoute<T>,
    implementation: Arc<T>,
}

impl TestSpecServer {
    /// A server on `session` without an implementation.
    #[must_use]
    pub fn new(session: TestSession) -> Self {
        Self {
            session: Arc::new(session),
            subjects: Vec::new(),
            endpoints: Vec::new(),
        }
    }

    /// Serves every spec that `T` is registered for in [`SPEC_IMPLS`](super::SPEC_IMPLS), on
    /// `implementation`.
    ///
    /// # Panics
    ///
    /// When `T` is served already. Also when `T` is registered for a spec and not for one it
    /// extends, and when one spec would be served twice at one address, which the catalog says only
    /// in a build with the `tooling` feature.
    #[must_use]
    pub fn serve<T: Send + Sync + 'static>(mut self, implementation: Arc<T>) -> Self {
        assert!(
            !self.subjects.contains(&TypeId::of::<T>()),
            "`{}` is already served",
            type_name::<T>()
        );
        self.subjects.push(TypeId::of::<T>());
        self.endpoints
            .extend(registry::routes_of::<T>().map(|(path, route)| Endpoint {
                path,
                operation: Arc::new(Served {
                    route,
                    implementation: Arc::clone(&implementation),
                }),
            }));
        self.check();

        self
    }

    /// A transport that calls this server. Each call runs in a request scope of its own.
    #[must_use]
    pub fn transport(&self) -> TestTransport {
        TestTransport::calling(self.clone())
    }

    /// Refuses what the catalog says is wrong with the served types.
    fn check(&self) {
        let served = |subject: &TypeDescriptor| self.subjects.contains(&subject.type_id);
        let missing = catalog::missing_extended_impls()
            .into_iter()
            .find(|missing| served(&missing.subject));
        let duplicate = catalog::duplicate_spec_impls()
            .into_iter()
            .find(|duplicate| {
                served(&duplicate.first.subject) && served(&duplicate.second.subject)
            });

        if let Some(missing) = missing {
            panic!("{missing}");
        }

        if let Some(duplicate) = duplicate {
            panic!("{duplicate}");
        }
    }

    /// Calls the operation at `path` with the tuple of its parameters in `request`.
    pub(super) async fn dispatch(
        &self,
        path: &str,
        request: TestMessage,
    ) -> Result<TestAnswer, TestDispatchError> {
        let operation = self.only_operation(path)?;
        let mut cx = TestSpecCall::open(&self.session)
            .await
            .map_err(TestDispatchError::Scope)?;
        let mut refused = cx.refused();
        let answered = operation.answer(&mut cx, request);
        let answer = tokio::select! {
            biased;

            answer = answered => answer,
            Ok(error) = &mut refused => return Err(TestDispatchError::Context(error)),
        };

        match refused.try_recv() {
            Ok(error) => Err(TestDispatchError::Context(error)),
            Err(_) => answer.map_err(TestDispatchError::Request),
        }
    }

    /// The one operation at `path`.
    fn only_operation(&self, path: &str) -> Result<&dyn Answer, TestDispatchError> {
        let mut endpoints = self
            .endpoints
            .iter()
            .filter(|endpoint| endpoint.path == path);
        let endpoint = endpoints
            .next()
            .ok_or_else(|| TestDispatchError::UnknownPath(path.to_owned()))?;

        match endpoints.next() {
            Some(_) => Err(TestDispatchError::AmbiguousPath(path.to_owned())),
            None => Ok(endpoint.operation.as_ref()),
        }
    }
}

impl<T: Send + Sync + 'static> Answer for Served<T> {
    fn answer<'a>(&'a self, cx: &'a mut TestSpecCall, request: TestMessage) -> TestReply<'a> {
        Box::pin(self.route.answer(&self.implementation, cx, request))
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
