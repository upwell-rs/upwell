//! End-to-end tests for eager scoped components over the test protocol.
//!
//! An eager component is built on every opening of its scope, whatever the call injects: an
//! eager connection component when the connection opens, and an eager request component on
//! every call, even one whose method injects nothing scoped. A component on the default
//! on-demand policy whose `#[init]` fails fails only the calls that use it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use upwell::{component, methods};
use upwell_test_utils::protocol::{
    TestApp, TestConnection, TestProtocolServer, TestRequest, TestSession,
};
use upwell_test_utils::{deadline, ok};

static CONNECTION_SPANS: AtomicU64 = AtomicU64::new(0);
static CALL_SPANS: AtomicU64 = AtomicU64::new(0);

/// Counts one [`ConnectionSpan`] build.
struct ConnectionBuild;

/// Counts one [`CallSpan`] build.
struct CallBuild;

impl Default for ConnectionBuild {
    fn default() -> Self {
        CONNECTION_SPANS.fetch_add(1, Ordering::SeqCst);

        Self
    }
}

impl Default for CallBuild {
    fn default() -> Self {
        CALL_SPANS.fetch_add(1, Ordering::SeqCst);

        Self
    }
}

/// An eager connection-scoped component, built when each connection opens.
#[component(scope = TestConnection, eager)]
struct ConnectionSpan {
    #[default]
    _build: ConnectionBuild,
}

/// An eager request-scoped component, built on every call.
#[component(scope = TestRequest, eager)]
struct CallSpan {
    #[default]
    _build: CallBuild,
}

/// A request-scoped component whose constructor always fails.
#[component(scope = TestRequest)]
struct Broken;

#[methods]
impl Broken {
    #[init]
    async fn init() -> Result<Self, std::io::Error> {
        Err(std::io::Error::other("the broken component cannot build"))
    }
}

/// The (connection, call) span counts so far.
fn spans() -> (u64, u64) {
    (
        CONNECTION_SPANS.load(Ordering::SeqCst),
        CALL_SPANS.load(Ordering::SeqCst),
    )
}

async fn start() -> TestProtocolServer {
    let app = TestApp::builder("scopes-eager-test")
        .auto_discover()
        .deny_unplanned()
        .build()
        .await
        .expect("build app");

    TestProtocolServer::start(app).await
}

/// Runs a call injecting nothing scoped and returns the span counts it read.
async fn ping(conn: &TestSession) -> Option<(u64, u64)> {
    deadline("ping", conn.call(|| async { ok(spans()) }))
        .await
        .ok()
}

/// Runs a call injecting the component that cannot build, and returns the span counts it
/// read, or `None` when the call failed.
async fn broken(conn: &TestSession) -> Option<(u64, u64)> {
    deadline(
        "broken",
        conn.call(|_broken: Arc<Broken>| async { ok(spans()) }),
    )
    .await
    .ok()
}

#[tokio::test]
async fn eager_components_are_built_on_every_opening_of_their_scope() {
    let server = start().await;
    let conn = server.connect().await;

    let first = ping(&conn).await;
    let second = ping(&conn).await;

    assert_eq!(
        first,
        Some((1, 1)),
        "the connection and a call injecting nothing build their eager components"
    );
    assert_eq!(second, Some((1, 2)), "each call opens and builds its own");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn a_failing_constructor_fails_only_the_calls_that_use_it() {
    let server = start().await;
    let conn = server.connect().await;

    let broken = broken(&conn).await;
    let ping = ping(&conn).await;

    assert_eq!(
        broken, None,
        "the call injecting the broken component fails"
    );
    assert!(ping.is_some(), "a call that does not use it still succeeds");

    server.shutdown([conn]).await;
}
