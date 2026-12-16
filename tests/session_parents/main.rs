//! End-to-end tests for request scopes opened under an application scope the app picks per
//! request, over the test protocol: `Singleton -> Session -> TestRequest`.
//!
//! [`Session`] lists [`TestRequest`] among its children, so a request may open under a session
//! or under the test connection. [`Sessions`] opens one durable [`Session`] per user and caches
//! it; a request for a user opens under that user's session, and a request without one opens
//! under a fresh connection. [`SessionClient`] counts how often a session builds it, and
//! [`Stamp`] names the runtime generation a reader resolved on.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use tempfile::TempDir;
use upwell::config::Toml;
use upwell::context::{Current, Scoped};
use upwell::scope::Root;
use upwell::{
    AppBuilder, AppRuntime, Cfg, ConfigManager, OpenScope, RunError, ScopeOpener, TryScopeWork,
    component, config, methods, scope, when,
};
use upwell_config::ResolverChain;
use upwell_test_utils::ok;
use upwell_test_utils::protocol::{TestApp, TestProtocol, TestProtocolServer, TestRequest};

mod ends;
mod generations;
mod placements;
mod routing;
mod validation;

/// How many [`SessionClient`]s every session built, across this binary.
static CLIENT_BUILDS: AtomicUsize = AtomicUsize::new(0);

/// The user the last [`EagerProbe`] saw, or `root` without a session.
static EAGER_SAW: Mutex<Option<String>> = Mutex::new(None);

/// One user's session: a durable scope requests may open under.
#[scope(parents = [Root], generations = durable, children = [TestRequest])]
pub struct Session {
    user: String,
}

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

/// A per-user client, built once per session.
#[component(scope = Session)]
struct SessionClient {
    #[default]
    user: String,
}

#[methods]
impl SessionClient {
    #[init]
    fn new(session: Arc<Session>) -> Self {
        CLIENT_BUILDS.fetch_add(1, Ordering::SeqCst);

        Self {
            user: session.user.clone(),
        }
    }
}

/// A request-scoped view of the request's session, if it runs under one, and of the stamp of
/// its generation.
#[component(scope = TestRequest)]
struct RequestView {
    client: Option<Arc<SessionClient>>,
    stamp: Arc<Stamp>,
}

impl RequestView {
    fn describe(&self) -> String {
        let user = self
            .client
            .as_ref()
            .map_or("root", |client| client.user.as_str());

        format!("{user}@{}", self.stamp.value)
    }
}

/// An eager request-scoped component recording the session it saw.
#[component(scope = TestRequest, eager)]
struct EagerProbe {}

#[methods]
impl EagerProbe {
    #[init]
    fn new(client: Option<Arc<SessionClient>>) -> Self {
        let user = client.map_or_else(|| String::from("root"), |client| client.user.clone());

        *EAGER_SAW.lock().expect("the probe lock is healthy") = Some(user);

        Self {}
    }
}

/// A singleton reading the active session's client through the invocation context.
#[component]
struct SessionReader {
    client: Scoped<Session, Arc<SessionClient>>,
}

/// One cached [`Session`] per user.
#[component]
struct Sessions {
    #[default]
    opener: Option<ScopeOpener<Session>>,
    #[default]
    open: Mutex<HashMap<String, OpenScope<Session>>>,
}

#[methods]
impl Sessions {
    #[init]
    fn new(opener: ScopeOpener<Session>) -> Self {
        Self {
            opener: Some(opener),
            open: Mutex::new(HashMap::new()),
        }
    }
}

impl Sessions {
    /// Drops the cache's handle to the session of `user`.
    fn forget(&self, user: &str) {
        self.open
            .lock()
            .expect("the session cache is healthy")
            .remove(user);
    }

    /// The cached session of `user`.
    fn get(&self, user: &str) -> Option<OpenScope<Session>> {
        self.open
            .lock()
            .expect("the session cache is healthy")
            .get(user)
            .cloned()
    }

    /// The session of `user`, opened on its first request.
    async fn session(&self, user: &str) -> OpenScope<Session> {
        if let Some(session) = self.get(user) {
            return session;
        }

        let opener = self.opener.as_ref().expect("an injected session opener");
        let session = opener
            .builder(Session {
                user: user.to_owned(),
            })
            .open_on_demand()
            .await
            .expect("the session opens");

        self.open
            .lock()
            .expect("the session cache is healthy")
            .entry(user.to_owned())
            .or_insert(session)
            .clone()
    }
}

/// Whether [`Watcher`] is enabled.
#[config(path = "gate")]
#[derive(Deserialize)]
struct GateCfg {
    accessor: bool,
}

/// A request-scoped value only an accessor reads.
#[component(scope = TestRequest)]
struct RequestValue {
    #[default]
    label: String,
}

#[methods]
impl RequestValue {
    #[init]
    fn new() -> Self {
        Self {
            label: String::from("request value"),
        }
    }
}

/// A singleton reading [`RequestValue`] through the invocation context, only while the gate
/// is open. Disabling it leaves no accessor on the request scope in the next generation.
#[component]
#[when(GateCfg.accessor)]
struct Watcher {
    value: Current<Arc<RequestValue>>,
}

/// A session component keeping the [`Watcher`] of the generation its session opened on.
#[component(scope = Session)]
struct SessionWatcher {
    watcher: Option<Arc<Watcher>>,
}

/// A config directory holding `value`.
fn config_dir(value: u32) -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("upwell-session-parents-")
        .tempdir()
        .expect("create temp config dir");

    write_value(dir.path(), value);

    dir
}

fn write_value(dir: &Path, value: u32) {
    write_config(dir, value, Gate::Open);
}

/// Whether [`GateCfg`] enables [`Watcher`].
#[derive(Clone, Copy)]
enum Gate {
    Open,
    Closed,
}

fn write_config(dir: &Path, value: u32, gate: Gate) {
    let accessor = matches!(gate, Gate::Open);

    fs::write(
        dir.join("application.toml"),
        format!("[stamp]\nvalue = {value}\n\n[gate]\naccessor = {accessor}\n"),
    )
    .expect("write config");
}

/// The app with the session components and the config in `dir`.
fn app(dir: &Path) -> AppBuilder<TestProtocol> {
    let config = ConfigManager::<Toml>::load_in_with_resolvers(dir, &[], ResolverChain::empty())
        .expect("load config");

    TestApp::builder("test-session-parents")
        .config_source(config)
        .config::<StampCfg>("stamp")
        .scope::<Session>()
        .component::<Stamp>()
        .component::<SessionClient>()
        .component::<RequestView>()
}

/// [`app`] with the [`Sessions`] cache.
fn with_sessions(dir: &Path) -> AppBuilder<TestProtocol> {
    app(dir).component::<Sessions>()
}

/// An application serving on the test protocol.
struct Served {
    server: TestProtocolServer,
    runtime: AppRuntime,
}

async fn build(builder: AppBuilder<TestProtocol>) -> Served {
    let app = builder.build().await.expect("app builds");
    let runtime = app.runtime().clone();
    let server = TestProtocolServer::start(app).await;

    Served { server, runtime }
}

impl Served {
    /// The session cache, a singleton of the application.
    fn sessions(&self) -> Arc<Sessions> {
        self.runtime
            .root()
            .get::<Sessions>()
            .expect("the session cache is a singleton")
    }

    /// Runs `work` in a request scope under the session of `user`, or without one under a
    /// connection opened now, so it runs on the current generation.
    async fn try_run<W, Targets>(
        &self,
        user: Option<&str>,
        work: W,
    ) -> Result<W::Output, RunError<W::Error>>
    where
        W: TryScopeWork<Targets>,
    {
        match user {
            Some(user) => {
                let session = self.sessions().session(user).await;

                self.server
                    .driver()
                    .requests()
                    .builder(TestRequest)
                    .under(&session)
                    .try_run(work)
                    .await
            }
            None => self.server.connect().await.call(work).await,
        }
    }

    /// What the request view reports for a request of `user`.
    async fn view(&self, user: Option<&str>) -> String {
        self.try_run(
            user,
            |view: Arc<RequestView>| async move { ok(view.describe()) },
        )
        .await
        .expect("the request runs")
    }

    /// The user of the session client a request of `user` injects optionally, or `root`.
    async fn client(&self, user: Option<&str>) -> String {
        self.try_run(user, |client: Option<Arc<SessionClient>>| async move {
            ok(client.map_or_else(|| String::from("root"), |client| client.user.clone()))
        })
        .await
        .expect("the request runs")
    }
}
