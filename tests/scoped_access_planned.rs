//! End-to-end tests for an entry that injects only a singleton whose `Current<T>` reads a
//! request-scoped value built from the request head: the entry plans what the accessor reads,
//! so the head is captured and the value may be built, also under `deny_unplanned`.
//!
//! A step a test takes around the request stands in for a protocol's middleware: it injects
//! components from the request scope before the handler runs. Its injections are part of the
//! plan of the entry it runs under.

use std::sync::Arc;

use upwell::context::{Current, ScopedError};
use upwell::{AppBuilder, DiError, Dynamic, EntryKey, component, methods, namespaced_id};
use upwell_test_utils::protocol::{
    TestApp, TestCall, TestDriver, TestHead, TestProtocol, TestProtocolServer, TestRequest,
    TestSession,
};
use upwell_test_utils::{deadline, ok};

/// The head value the request's identity comes from.
const USER: &str = "x-user";

/// An entry injecting only the singleton desk.
const DESK_USER: EntryKey = namespaced_id!(EntryKey, "test/desk.user");

/// An entry injecting only the singleton probe.
const DESK_PROBE: EntryKey = namespaced_id!(EntryKey, "test/desk.probe");

/// An entry injecting only [`Unrelated`], plus what middleware injects ahead of the handler.
const UNRELATED_REQUEST_DESK: EntryKey = namespaced_id!(EntryKey, "test/desk.unrelated.request");
const UNRELATED_SINGLETON_DESK: EntryKey =
    namespaced_id!(EntryKey, "test/desk.unrelated.singleton");
const UNRELATED_EAGER_DESK: EntryKey = namespaced_id!(EntryKey, "test/desk.unrelated.eager");

/// A request-scoped identity built from the request head.
#[component(scope = TestRequest)]
struct Identity {
    #[default]
    user: Option<String>,
}

#[methods]
impl Identity {
    #[init]
    async fn init(head: TestHead) -> Self {
        Self {
            user: head.get(USER).map(str::to_owned),
        }
    }
}

/// A singleton reading the request's identity on each call.
#[component]
struct Desk {
    identity: Current<Arc<Identity>>,
}

impl Desk {
    async fn user(&self) -> Result<Option<String>, ScopedError> {
        Ok(self.identity.get().await?.user.clone())
    }
}

/// A request-scoped desk reading the request's identity on each call, which only middleware
/// injects.
#[component(scope = TestRequest)]
struct RequestDesk {
    identity: Current<Arc<Identity>>,
}

/// A request-scoped component that reads nothing of the request.
#[component(scope = TestRequest)]
struct Unrelated {}

/// An eager request-scoped desk reading the request's identity, which only middleware
/// injects.
#[component(scope = TestRequest, eager)]
struct EagerDesk {
    identity: Current<Arc<Identity>>,
}

/// The user `identity` holds, or an empty string.
async fn user_of(identity: &Current<Arc<Identity>>) -> String {
    identity
        .get()
        .await
        .expect("the middleware reads the identity")
        .user
        .clone()
        .unwrap_or_default()
}

/// A type nothing provides.
struct Absent;

/// A request-scoped component whose construction fails: nothing provides its dynamic
/// dependency.
#[component(scope = TestRequest)]
struct Broken {
    _absent: Dynamic<Arc<Absent>>,
}

/// A request-scoped component no application registers.
#[component(scope = TestRequest)]
struct Unregistered {}

/// A singleton reading a target that fails to build and one nothing provides.
#[component]
struct Probe {
    broken: Current<Arc<Broken>>,
    unregistered: Current<Option<Arc<Unregistered>>>,
}

/// An application with every component and the entries reaching them.
fn app() -> AppBuilder<TestProtocol> {
    TestApp::builder("test-scoped-access-planned")
        .component::<Identity>()
        .component::<Desk>()
        .component::<Broken>()
        .component::<Probe>()
        .component::<RequestDesk>()
        .component::<Unrelated>()
        .scope_entry::<TestRequest, (Arc<Desk>,)>(DESK_USER)
        .scope_entry::<TestRequest, (Arc<Probe>,)>(DESK_PROBE)
        .scope_entry::<TestRequest, (Arc<Unrelated>, Arc<RequestDesk>)>(UNRELATED_REQUEST_DESK)
        .scope_entry::<TestRequest, (Arc<Unrelated>, Arc<Desk>)>(UNRELATED_SINGLETON_DESK)
}

/// Serves `builder` and opens one connection on it.
async fn serve(builder: AppBuilder<TestProtocol>) -> (TestProtocolServer, TestSession) {
    let server = TestProtocolServer::start(builder.build().await.expect("app builds")).await;
    let session = server.connect().await;

    (server, session)
}

/// Starts a request running `entry`, carrying the user `ada` in its head.
fn request(session: &TestSession, entry: EntryKey) -> TestCall<'_> {
    session
        .request()
        .entry(entry)
        .head(TestHead::new().with(USER, "ada"))
        .start()
}

/// What the singleton desk reads for a request to the `DESK_USER` entry.
async fn user(session: &TestSession) -> Option<String> {
    deadline(
        "user call",
        session
            .request()
            .entry(DESK_USER)
            .head(TestHead::new().with(USER, "ada"))
            .call(|desk: Arc<Desk>| async move {
                ok(desk.user().await.expect("the desk reads the identity"))
            }),
    )
    .await
    .expect("the user call runs")
}

#[tokio::test]
async fn an_accessor_reads_a_value_built_from_the_captured_head() {
    let (server, session) = serve(app()).await;

    assert_eq!(user(&session).await.as_deref(), Some("ada"));

    server.shutdown([session]).await;
}

#[tokio::test]
async fn an_accessor_read_is_declared_under_deny_unplanned() {
    let (server, session) = serve(app().deny_unplanned()).await;

    assert_eq!(user(&session).await.as_deref(), Some("ada"));

    server.shutdown([session]).await;
}

#[tokio::test]
async fn a_target_that_fails_to_build_keeps_its_source_apart_from_an_absent_one() {
    let (server, session) = serve(app()).await;

    let (construction_failed, absent_is_none) = deadline(
        "probe call",
        session
            .request()
            .entry(DESK_PROBE)
            .head(TestHead::new().with(USER, "ada"))
            .call(|probe: Arc<Probe>| async move {
                let broken = probe.broken.get().await;
                let unregistered = probe.unregistered.get().await;
                let construction_failed = matches!(
                    broken,
                    Err(ScopedError::Resolution { source, .. })
                        if matches!(*source, DiError::MissingComponent(_))
                );

                ok((construction_failed, matches!(unregistered, Ok(None))))
            }),
    )
    .await
    .expect("the probe call runs");

    assert!(
        construction_failed,
        "a missing dependency of the target is a resolution failure with its source"
    );
    assert!(
        absent_is_none,
        "an optional target nothing provides is none"
    );

    server.shutdown([session]).await;
}

/// What the middleware step reported for a request to `entry`, an entry that injects only
/// [`Unrelated`] besides what the middleware injects: the user its desk read.
async fn seen_by_middleware<D, Read>(
    builder: AppBuilder<TestProtocol>,
    entry: EntryKey,
    read: Read,
) -> String
where
    D: upwell::FromContainer,
    Read: AsyncFnOnce(D) -> String,
{
    let (server, session) = serve(builder).await;
    let mut call = request(&session, entry);
    let desk = call
        .inject::<D>()
        .await
        .expect("the middleware injects its desk");
    let seen = call.enter(read(desk)).await;

    drop(call);
    server.shutdown([session]).await;

    seen
}

#[tokio::test]
async fn middleware_injecting_an_accessor_owner_the_route_never_reaches_captures_the_head() {
    let seen = seen_by_middleware(
        app(),
        UNRELATED_REQUEST_DESK,
        |desk: Arc<RequestDesk>| async move { user_of(&desk.identity).await },
    )
    .await;

    assert_eq!(seen, "ada");
}

#[tokio::test]
async fn middleware_injecting_a_built_singleton_with_an_accessor_captures_the_head() {
    let seen = seen_by_middleware(
        app(),
        UNRELATED_SINGLETON_DESK,
        |desk: Arc<Desk>| async move { user_of(&desk.identity).await },
    )
    .await;

    assert_eq!(seen, "ada");
}

#[tokio::test]
async fn an_eager_accessor_owner_reads_a_declared_value_under_deny_unplanned() {
    let builder = app()
        .component::<EagerDesk>()
        .scope_entry::<TestRequest, (Arc<Unrelated>, Arc<EagerDesk>)>(UNRELATED_EAGER_DESK)
        .deny_unplanned();
    let seen = seen_by_middleware(
        builder,
        UNRELATED_EAGER_DESK,
        |desk: Arc<EagerDesk>| async move { user_of(&desk.identity).await },
    )
    .await;

    assert_eq!(seen, "ada");
}

/// Whether an eager-only opening of the request scope of `builder` binds the request head.
async fn eager_opening_binds_the_head(builder: AppBuilder<TestProtocol>) -> bool {
    let app = builder.build().await.expect("app builds");
    let driver = TestDriver::new(app.runtime()).expect("the test scopes are declared");
    let session = driver.connect().await.expect("the connection opens");
    let scope = session
        .request()
        .start()
        .open()
        .await
        .expect("the request scope opens");

    scope.resolve::<TestHead>().await.ok().flatten().is_some()
}

#[tokio::test]
async fn an_eager_only_opening_binds_the_seeds_an_accessor_reads_and_only_then() {
    let accessed = app();
    let plain = TestApp::builder("test-scoped-access-plain").component::<Identity>();

    assert!(
        eager_opening_binds_the_head(accessed).await,
        "the accessor's identity reads the head"
    );
    assert!(
        !eager_opening_binds_the_head(plain).await,
        "an application without accessors copies no head"
    );
}
