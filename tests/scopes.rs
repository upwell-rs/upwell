//! End-to-end tests for scoped dependencies over the test protocol.
//!
//! Each scope's identity is a `#[default]` field seeded from an atomic counter, so
//! an instance's id is fixed for its lifetime: a connection-scoped instance keeps
//! one id across the calls on its connection, a request-scoped instance gets a
//! fresh id per call, and a transient gets a fresh id per resolution. The tests
//! assert exactly those relationships by reading the ids back through calls.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use upwell::{Dep, Lazy, component, injectable};
use upwell_test_utils::protocol::{
    TestApp, TestConnection, TestPeer, TestProtocolServer, TestRequest, TestSession,
};
use upwell_test_utils::{deadline, ok};

static CONNECTION_IDS: AtomicU64 = AtomicU64::new(1);
static REQUEST_IDS: AtomicU64 = AtomicU64::new(1);
static TRACE_IDS: AtomicU64 = AtomicU64::new(1);
static TRACED_IDS: AtomicU64 = AtomicU64::new(1);

/// Connection-scoped: one id per connection.
struct ConnId(u64);

impl Default for ConnId {
    fn default() -> Self {
        Self(CONNECTION_IDS.fetch_add(1, Ordering::Relaxed))
    }
}

/// Request-scoped: one id per call.
struct ReqId(u64);

impl Default for ReqId {
    fn default() -> Self {
        Self(REQUEST_IDS.fetch_add(1, Ordering::Relaxed))
    }
}

/// Transient: one id per resolution.
struct TraceId(u64);

impl Default for TraceId {
    fn default() -> Self {
        Self(TRACE_IDS.fetch_add(1, Ordering::Relaxed))
    }
}

/// Identity of a [`TracedState`]: one id per build, so a build that ran twice shows a gap.
struct TracedId(u64);

impl Default for TracedId {
    fn default() -> Self {
        Self(TRACED_IDS.fetch_add(1, Ordering::Relaxed))
    }
}

/// Connection-scoped component; depends on the framework-seeded peer.
#[component(scope = TestConnection)]
struct ConnState {
    _peer: TestPeer,
    #[default]
    id: ConnId,
}

/// Request-scoped component; depends on the connection-scoped one.
#[component(scope = TestRequest)]
struct ReqState {
    conn: Arc<ConnState>,
    #[default]
    id: ReqId,
}

/// Request-scoped component whose eager edges follow `#[default]` and lazy fields, so a
/// planned edge read by the wrong position would resolve the wrong dependency.
#[component(scope = TestRequest)]
struct MixedState {
    #[default]
    _id: ReqId,
    trace: Lazy<Arc<Trace>>,
    req: Arc<ReqState>,
    markers: Vec<Arc<dyn ScopedMarker>>,
    conn: Arc<ConnState>,
}

/// Request-scoped component whose transient edge needs construction, so its factory gives up
/// the synchronous path after its `#[default]` field and builds through the async one.
#[component(scope = TestRequest)]
struct TracedState {
    #[default]
    id: TracedId,
    req: Arc<ReqState>,
    trace: Arc<Trace>,
}

/// Transient component, rebuilt on each resolution.
#[component(scope = upwell::scope::Transient)]
struct Trace {
    #[default]
    id: TraceId,
}

#[injectable]
trait ScopedMarker: Send + Sync {
    fn name(&self) -> &'static str;
}

#[component(provide = dyn ScopedMarker, after = RequestMarker)]
struct RootMarker;

impl ScopedMarker for RootMarker {
    fn name(&self) -> &'static str {
        "root"
    }
}

#[component(scope = TestRequest, provide = dyn ScopedMarker)]
struct RequestMarker;

impl ScopedMarker for RequestMarker {
    fn name(&self) -> &'static str {
        "request"
    }
}

/// Builds the app, serves it on the test protocol, and returns the server so the test can open
/// several independent connections.
async fn start() -> TestProtocolServer {
    let app = TestApp::builder("scopes-test")
        .auto_discover()
        .build()
        .await
        .expect("build app");

    TestProtocolServer::start(app).await
}

/// Returns (connection id, request id) for one call.
async fn ids(conn: &TestSession) -> (u64, u64) {
    deadline(
        "ids call",
        conn.call(|req: Arc<ReqState>| async move { ok((req.conn.id.0, req.id.0)) }),
    )
    .await
    .expect("ids call runs")
}

#[tokio::test]
async fn connection_scope_is_stable_within_a_connection() {
    let server = start().await;
    let conn = server.connect().await;

    let (c1, r1) = ids(&conn).await;
    let (c2, r2) = ids(&conn).await;

    assert_eq!(c1, c2, "connection-scoped id is stable across calls");
    assert_ne!(r1, r2, "request-scoped id is fresh per call");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn connection_scope_differs_across_connections() {
    let server = start().await;

    let first = server.connect().await;
    let second = server.connect().await;

    let (c1, _) = ids(&first).await;
    let (c2, _) = ids(&second).await;

    assert_ne!(
        c1, c2,
        "each connection gets its own connection-scoped instance"
    );

    server.shutdown([first, second]).await;
}

#[tokio::test]
async fn transient_is_fresh_per_resolution() {
    let server = start().await;
    let conn = server.connect().await;

    let (a, b) = deadline(
        "two_traces call",
        conn.call(|a: Arc<Trace>, b: Arc<Trace>| async move { ok((a.id.0, b.id.0)) }),
    )
    .await
    .expect("two_traces call runs");

    assert_ne!(a, b, "two transient resolutions yield distinct instances");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn provider_order_is_global_across_visible_scopes() {
    let server = start().await;
    let conn = server.connect().await;

    let names = deadline(
        "ordered_markers call",
        conn.call(|markers: Vec<Arc<dyn ScopedMarker>>| async move { ok(names(&markers)) }),
    )
    .await
    .expect("ordered_markers call runs");

    assert_eq!(names, ["request", "root"]);

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn generated_factory_reads_each_edge_at_its_declared_position() {
    let server = start().await;
    let conn = server.connect().await;

    let (conn_id, req_conn_id, markers, trace) = deadline(
        "mixed call",
        conn.call(|mixed: Arc<MixedState>| async move {
            let trace = mixed.trace.get_or_create().await.is_ok();

            ok((
                mixed.conn.id.0,
                mixed.req.conn.id.0,
                names(&mixed.markers),
                trace,
            ))
        }),
    )
    .await
    .expect("mixed call runs");

    assert_eq!(
        conn_id, req_conn_id,
        "the connection edge and the request state's connection are the same instance"
    );
    assert_eq!(
        markers,
        ["request", "root"],
        "the collection edge resolves every provider in order"
    );
    assert!(trace, "the lazy edge still resolves through its own handle");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn a_factory_falling_back_to_its_async_path_builds_its_defaults_once() {
    let server = start().await;
    let conn = server.connect().await;
    let first = TRACED_IDS.load(Ordering::Relaxed);

    let (id, resolved) = deadline(
        "traced call",
        conn.call(|traced: Arc<TracedState>| async move {
            let resolved = traced.req.conn.id.0 > 0 && traced.trace.id.0 > 0;

            ok((traced.id.0, resolved))
        }),
    )
    .await
    .expect("traced call runs");

    assert!(resolved, "the planned and transient edges both resolve");
    assert_eq!(
        (id, TRACED_IDS.load(Ordering::Relaxed)),
        (first, first + 1),
        "the call built its traced state's default once, not once per factory path"
    );

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn live_handles_onto_a_request_component_do_not_share_a_cell() {
    let server = start().await;
    let conn = server.connect().await;

    // Replaces the request state behind one live handle, and reads whether a second live
    // handle onto the same component still reads the instance the request built.
    let unchanged = deadline(
        "live_handles call",
        conn.call(|first: Dep<ReqState>, second: Dep<ReqState>| async move {
            let built = second.snapshot();

            first.replace(Arc::new(ReqState {
                conn: Arc::clone(&built.conn),
                id: ReqId(0),
            }));

            ok(Arc::ptr_eq(&second.snapshot(), &built))
        }),
    )
    .await
    .expect("live_handles call runs");

    assert!(
        unchanged,
        "the generated factory stores a fixed handle, so each live read gets its own cell"
    );

    server.shutdown([conn]).await;
}

/// The names of `markers`, in order.
fn names(markers: &[Arc<dyn ScopedMarker>]) -> Vec<String> {
    markers
        .iter()
        .map(|marker| marker.name().to_string())
        .collect()
}
