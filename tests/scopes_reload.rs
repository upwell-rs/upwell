//! End-to-end tests for calls and connections across a runtime commit, over the test protocol.
//!
//! [`Stamp`] is a singleton built from the config value of its runtime generation, so the
//! value a scoped component reads through it names the generation that component resolved on.
//! Rewriting the config file and reloading commits a new generation while connections and
//! calls are open.
use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use tempfile::TempDir;
use tokio::sync::Notify;
use upwell::config::Toml;
use upwell::{AppRuntime, Cfg, ConfigManager, Dep, Lazy, component, config, methods};
use upwell_config::ResolverChain;
use upwell_test_utils::protocol::{
    TestApp, TestConnection, TestProtocolServer, TestRequest, TestSession,
};
use upwell_test_utils::{deadline, ok};

/// Fired when a parked call has resolved its request scope.
static PARKED: Notify = Notify::const_new();

/// Lets a parked call continue.
static RELEASE: Notify = Notify::const_new();

/// The config each runtime generation's [`Stamp`] is built from.
#[config(path = "stamp")]
#[derive(Deserialize)]
struct StampCfg {
    value: u32,
}

/// A singleton holding the config value its generation was built from.
#[component]
struct Stamp {
    #[default]
    value: u32,
}

#[methods]
impl Stamp {
    #[init]
    fn new(cfg: Cfg<StampCfg>) -> Self {
        Self {
            value: cfg.get().value,
        }
    }
}

/// A connection-scoped reader of [`Stamp`].
#[component(scope = TestConnection)]
struct ConnStamp {
    stamp: Arc<Stamp>,
}

/// A request-scoped reader of [`Stamp`].
#[component(scope = TestRequest)]
struct CallStamp {
    stamp: Arc<Stamp>,
}

/// Declares a component in `$scope` injecting live handles: a `Dep` on [`Stamp`] and the
/// `Cfg` it is built from. The same field types compile under every generation policy.
macro_rules! live_reader {
    ($name:ident, $scope:path) => {
        /// A reader of [`Stamp`] and its config through live handles.
        #[component(scope = $scope)]
        struct $name {
            stamp: Dep<Stamp>,
            #[config("stamp")]
            cfg: Cfg<StampCfg>,
        }

        impl $name {
            fn values(&self) -> (u32, u32) {
                (self.stamp.get().value, self.cfg.get().value)
            }
        }
    };
}

live_reader!(ConnLive, TestConnection);
live_reader!(CallLive, TestRequest);

/// An app over a config file holding `value`, served on the test protocol, with its runtime
/// and the config directory.
async fn start(value: u32) -> (TestProtocolServer, AppRuntime, TempDir) {
    let dir = tempfile::Builder::new()
        .prefix("upwell-scopes-reload-")
        .tempdir()
        .expect("create temp config dir");

    write_value(dir.path(), value);

    let config =
        ConfigManager::<Toml>::load_in_with_resolvers(dir.path(), &[], ResolverChain::empty())
            .expect("load config");
    let app = TestApp::builder("scopes-reload-test")
        .config_source(config)
        .auto_discover()
        .build()
        .await
        .expect("build app");
    let runtime = app.runtime().clone();

    (TestProtocolServer::start(app).await, runtime, dir)
}

fn write_value(dir: &Path, value: u32) {
    fs::write(
        dir.join("application.toml"),
        format!("[stamp]\nvalue = {value}\n"),
    )
    .expect("write config");
}

/// Rewrites the config to `value` and commits the generation built from it.
async fn commit(runtime: &AppRuntime, dir: &Path, value: u32) {
    write_value(dir, value);

    let report = runtime.reload_config().await.expect("reload succeeds");

    assert!(
        report.is_committed(),
        "a changed value commits a generation"
    );
}

/// Runs a call injecting nothing, so it only makes sure its connection is open.
async fn ping(conn: &TestSession) -> (u32, u32) {
    deadline("ping", conn.call(|| async { ok((0, 0)) }))
        .await
        .expect("the ping runs")
}

/// The stamps the call's request and connection scopes read.
async fn stamps(conn: &TestSession) -> (u32, u32) {
    deadline(
        "stamps",
        conn.call(|call: Arc<CallStamp>, conn: Arc<ConnStamp>| async move {
            ok((call.stamp.value, conn.stamp.value))
        }),
    )
    .await
    .expect("the stamps call runs")
}

/// What the call's request and connection scopes read through `Dep` and `Cfg` handles.
async fn live(conn: &TestSession) -> ((u32, u32), (u32, u32)) {
    deadline(
        "live",
        conn.call(|call: Arc<CallLive>, conn: Arc<ConnLive>| async move {
            ok((call.values(), conn.values()))
        }),
    )
    .await
    .expect("the live call runs")
}

/// Resolves its request stamp, parks until released, then builds the connection stamp.
async fn parked(conn: &TestSession) -> (u32, u32) {
    deadline(
        "parked",
        conn.call(
            |call: Arc<CallStamp>, conn: Lazy<Arc<ConnStamp>>| async move {
                PARKED.notify_one();
                RELEASE.notified().await;

                let conn = conn
                    .get_or_create()
                    .await
                    .expect("the connection stamp builds on demand");

                ok((call.stamp.value, conn.stamp.value))
            },
        ),
    )
    .await
    .expect("the parked call runs")
}

#[tokio::test]
async fn a_call_in_flight_across_a_commit_resolves_on_its_own_generation() {
    let (server, runtime, dir) = start(1).await;
    let conn = server.connect().await;

    let (stamps, ()) = tokio::join!(parked(&conn), async {
        PARKED.notified().await;
        commit(&runtime, dir.path(), 2).await;
        RELEASE.notify_one();
    });

    assert_eq!(
        stamps,
        (1, 1),
        "a slot built on demand after the commit still comes from the call's generation"
    );

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn calls_on_a_connection_opened_before_a_commit_stay_on_its_generation() {
    let (server, runtime, dir) = start(1).await;
    let old = server.connect().await;
    let opened = ping(&old).await;

    commit(&runtime, dir.path(), 2).await;

    let new = server.connect().await;
    let on_old = stamps(&old).await;
    let on_new = stamps(&new).await;

    assert_eq!(opened, (0, 0));
    assert_eq!(
        on_old,
        (1, 1),
        "calls, and connection slots built on demand, run on their connection's generation"
    );
    assert_eq!(
        on_new,
        (2, 2),
        "a new connection opens on the committed one"
    );

    server.shutdown([old, new]).await;
}

#[tokio::test]
async fn live_handles_resolve_in_pinned_and_durable_scopes_across_a_commit() {
    let (server, runtime, dir) = start(1).await;
    let old = server.connect().await;
    let opened = ping(&old).await;

    commit(&runtime, dir.path(), 2).await;

    let new = server.connect().await;
    let on_old = live(&old).await;
    let on_new = live(&new).await;

    assert_eq!(opened, (0, 0));
    assert_eq!(
        on_old,
        ((1, 2), (1, 2)),
        "a Dep on a restarted singleton keeps the old connection's generation; a Cfg reads \
         the committed config"
    );
    assert_eq!(on_new, ((2, 2), (2, 2)));

    server.shutdown([old, new]).await;
}
