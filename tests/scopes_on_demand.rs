//! End-to-end tests for scopes that build only what a call uses, over the test protocol.
//!
//! Each scoped component counts its builds, and every call returns the counts, so a test
//! reads back which scopes built what: a connection builds its components the first time a
//! call injects them, and a call that plans nothing still opens its request scope
//! when a handler resolves from it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use upwell::{Deferred, Lazy, component};
use upwell_test_utils::protocol::{
    TestApp, TestConnection, TestProtocolServer, TestRequest, TestSession,
};
use upwell_test_utils::{deadline, ok};

static CONNECTION_BUILDS: AtomicU64 = AtomicU64::new(0);
static REQUEST_BUILDS: AtomicU64 = AtomicU64::new(0);

/// Counts one [`ConnState`] build.
struct ConnBuild;

/// Counts one [`ReqState`] build.
struct ReqBuild;

impl Default for ConnBuild {
    fn default() -> Self {
        CONNECTION_BUILDS.fetch_add(1, Ordering::SeqCst);

        Self
    }
}

impl Default for ReqBuild {
    fn default() -> Self {
        REQUEST_BUILDS.fetch_add(1, Ordering::SeqCst);

        Self
    }
}

/// A connection-scoped component no call needs until `connection` runs.
#[component(scope = TestConnection)]
struct ConnState {
    #[default]
    _build: ConnBuild,
}

/// A request-scoped component only the lazy and deferred calls reach, through a lazy handle.
#[component(scope = TestRequest)]
struct ReqState {
    #[default]
    _build: ReqBuild,
}

/// The (connection, request) build counts so far.
fn builds() -> (u64, u64) {
    (
        CONNECTION_BUILDS.load(Ordering::SeqCst),
        REQUEST_BUILDS.load(Ordering::SeqCst),
    )
}

async fn start() -> TestProtocolServer {
    let app = TestApp::builder("scopes-on-demand-test")
        .auto_discover()
        .build()
        .await
        .expect("build app");

    TestProtocolServer::start(app).await
}

/// Runs a call injecting nothing scoped and returns the build counts it read.
async fn ping(conn: &TestSession) -> (u64, u64) {
    deadline("ping", conn.call(|| async { ok(builds()) }))
        .await
        .expect("the ping runs")
}

/// Runs a call injecting the connection-scoped component and returns the build counts.
async fn connection(conn: &TestSession) -> (u64, u64) {
    deadline(
        "connection",
        conn.call(|_state: Arc<ConnState>| async { ok(builds()) }),
    )
    .await
    .expect("the connection call runs")
}

/// Plans nothing, then builds the request-scoped component through its lazy handle.
async fn lazy_request(conn: &TestSession) -> (u64, u64) {
    deadline(
        "lazy_request",
        conn.call(|state: Lazy<Arc<ReqState>>| async move {
            state
                .get_or_create()
                .await
                .expect("the request scope opens and builds its component");

            ok(builds())
        }),
    )
    .await
    .expect("the lazy call runs")
}

/// Injects the request-scoped component through a deferred handle alone, reporting no builds
/// when the handle reads nothing.
async fn deferred_request(conn: &TestSession) -> (u64, u64) {
    deadline(
        "deferred_request",
        conn.call(|state: Deferred<ReqState>| async move {
            ok(state.try_get().map_or((0, 0), |_| builds()))
        }),
    )
    .await
    .expect("the deferred call runs")
}

#[tokio::test]
async fn a_connection_builds_its_components_when_a_call_first_injects_them() {
    let server = start().await;
    let conn = server.connect().await;

    let before = ping(&conn).await;
    let first = connection(&conn).await;
    let second = connection(&conn).await;

    assert_eq!(before, (0, 0), "opening a connection builds nothing");
    assert_eq!(first, (1, 0), "the first call injecting it builds it");
    assert_eq!(second, (1, 0), "later calls on the connection reuse it");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn a_call_planning_nothing_opens_its_scope_when_its_handler_resolves_from_it() {
    let server = start().await;
    let conn = server.connect().await;

    let first = lazy_request(&conn).await;
    let second = lazy_request(&conn).await;

    assert_eq!(first, (0, 1));
    assert_eq!(second, (0, 2), "each call opens its own request scope");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn a_call_injecting_only_a_deferred_handle_builds_its_target() {
    let server = start().await;
    let conn = server.connect().await;

    let first = deferred_request(&conn).await;

    assert_eq!(first, (0, 1), "the handle's target is built for the call");

    server.shutdown([conn]).await;
}
