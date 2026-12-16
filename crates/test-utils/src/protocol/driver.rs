//! Opening connections and making requests on them.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use upwell_app::{AppRuntime, OpenScope, RunError, ScopeOpener, Seeds, TryScopeWork};
use upwell_core::EntryKey;
use upwell_di::context::TargetRef;

use super::call::TestCall;
use super::scopes::{TestConnection, TestRequest, TestTarget};
use super::seeds::{TestHead, TestPeer};

/// Opens [`TestConnection`]s on one application runtime, as a protocol's serve loop does.
///
/// Made from the runtime a serving [`TestRuntime`](super::TestRuntime) runs on, through
/// [`TestProtocolServer`](super::TestProtocolServer), or with [`new`](Self::new) from a built
/// application's runtime, without serving it. Cloning it is cheap, and clones number their
/// connections together.
#[derive(Clone)]
pub struct TestDriver {
    connections: ScopeOpener<TestConnection>,
    requests: ScopeOpener<TestRequest>,
    peers: Arc<AtomicU64>,
}

/// One open connection: a [`TestConnection`] instance requests open under.
///
/// The instance ends when the last handle to it goes, this one and any request scope still
/// open under it.
pub struct TestSession {
    scope: OpenScope<TestConnection>,
    requests: ScopeOpener<TestRequest>,
    peer: TestPeer,
}

/// The inputs of one request on a [`TestSession`]: the entry it runs, its seeds and its head.
#[must_use = "a request does nothing until it is called or started"]
pub struct TestRequestBuilder<'s> {
    session: &'s TestSession,
    entry: Option<EntryKey>,
    seeds: Seeds,
    head: TestHead,
}

impl TestDriver {
    /// A driver opening scopes on `runtime`.
    ///
    /// # Errors
    ///
    /// When the runtime's protocol does not declare the test protocol's scopes.
    pub fn new(runtime: &AppRuntime) -> upwell_app::Result<Self> {
        Ok(Self {
            connections: runtime.opener()?,
            requests: runtime.opener()?,
            peers: Arc::new(AtomicU64::new(1)),
        })
    }

    /// Opens a connection whose scope builds only its seeds and eager components.
    ///
    /// # Errors
    ///
    /// When an eager component of the connection scope fails to build.
    pub async fn connect(&self) -> upwell_app::Result<TestSession> {
        self.connect_with(Seeds::new()).await
    }

    /// Opens a connection as [`connect`](Self::connect) does, with `seeds` beside its peer.
    ///
    /// # Errors
    ///
    /// As [`connect`](Self::connect), and when a seed has no slot in the connection scope.
    pub async fn connect_with(&self, seeds: Seeds) -> upwell_app::Result<TestSession> {
        let peer = TestPeer {
            id: self.peers.fetch_add(1, Ordering::Relaxed),
        };
        let scope = self
            .connections
            .builder(TestConnection)
            .seed(peer.clone())
            .seeds(seeds)
            .open_on_demand()
            .await?;

        Ok(TestSession {
            scope,
            requests: self.requests.clone(),
            peer,
        })
    }

    /// The opener of the connection scope.
    pub fn connections(&self) -> &ScopeOpener<TestConnection> {
        &self.connections
    }

    /// The opener of the request scope.
    pub fn requests(&self) -> &ScopeOpener<TestRequest> {
        &self.requests
    }
}

impl TestSession {
    /// The connection's peer, as its scope holds it.
    pub fn peer(&self) -> &TestPeer {
        &self.peer
    }

    /// The connection's scope instance.
    pub fn scope(&self) -> &OpenScope<TestConnection> {
        &self.scope
    }

    /// Runs `work` in a fresh request scope with an empty head, as
    /// [`request`](Self::request)`().call(work)` does.
    ///
    /// # Errors
    ///
    /// As [`TestRequestBuilder::call`].
    pub async fn call<W, Targets>(&self, work: W) -> Result<W::Output, RunError<W::Error>>
    where
        W: TryScopeWork<Targets>,
    {
        self.request().call(work).await
    }

    /// Starts describing a request on this connection.
    pub fn request(&self) -> TestRequestBuilder<'_> {
        TestRequestBuilder {
            session: self,
            entry: None,
            seeds: Seeds::new(),
            head: TestHead::new(),
        }
    }

    pub(super) fn requests(&self) -> &ScopeOpener<TestRequest> {
        &self.requests
    }
}

impl<'s> TestRequestBuilder<'s> {
    /// Runs the request as the entry with stable identity `key`, which the application
    /// registered into [`TestRequest`]: its scope builds what the entry's plan lists, as a
    /// routed RPC call or HTTP request does.
    pub fn entry(mut self, key: EntryKey) -> Self {
        self.entry = Some(key);

        self
    }

    /// Fills the request scope's factory-less slot for `T` with `value`.
    pub fn seed<T: std::any::Any + Send + Sync>(mut self, value: T) -> Self {
        self.seeds.insert(value);

        self
    }

    /// Fills the request scope's factory-less slots with every seed of `seeds`.
    pub fn seeds(mut self, seeds: Seeds) -> Self {
        self.seeds.extend(seeds);

        self
    }

    /// The request's head, as it is when the scope opens or something first reads it.
    pub fn head(mut self, head: TestHead) -> Self {
        self.head = head;

        self
    }

    /// Starts the request without opening its scope, so a test can act between the steps a
    /// protocol takes: change the head, open the scope, inject from it.
    pub fn start(self) -> TestCall<'s> {
        TestCall::new(self.session, self.entry, self.seeds, self.head)
    }

    /// Runs `work`, a closure of injectable targets, in a fresh request scope, and closes the
    /// scope when the work finishes (anything the work still shares keeps it alive).
    ///
    /// Without an entry the work is planned like an entry whose targets are its parameters,
    /// as [`ScopeBuilder::try_run`](upwell_app::ScopeBuilder::try_run) plans it. With one, the
    /// scope opens with the entry's plan and the work resolves its targets from it, as a
    /// protocol's handler does. Either way the head is seeded and the work runs in the
    /// request's invocation context, whose target is [`TestTarget`].
    ///
    /// # Errors
    ///
    /// [`RunError::Scope`] when the scope fails to open or a target fails to resolve, and
    /// [`RunError::Work`] with the work's own error.
    pub async fn call<W, Targets>(self, work: W) -> Result<W::Output, RunError<W::Error>>
    where
        W: TryScopeWork<Targets>,
    {
        if self.entry.is_some() {
            return self.start().run(work).await;
        }

        self.session
            .requests
            .builder(TestRequest)
            .under(&self.session.scope)
            .seed(self.head)
            .seeds(self.seeds)
            .try_run_as(TargetRef::from_static(&TestTarget), work)
            .await
    }
}
