use std::sync::Arc;

use upwell_app::{AppBuilder, RunError};
use upwell_core::{EntryKey, Scope};
use upwell_di::Component;
use upwell_di::context::InvocationContext;

use super::*;
use crate::{TestEnvironment, ok};

const READS_HEAD: EntryKey = upwell_core::namespaced_id!(EntryKey, "test/reads-head");
const READS_NOTHING: EntryKey = upwell_core::namespaced_id!(EntryKey, "test/reads-nothing");
const READS_CLOCK: EntryKey = upwell_core::namespaced_id!(EntryKey, "test/reads-clock");
const TENANT: &str = "tenant";

fn builder(environment: &TestEnvironment) -> AppBuilder<TestProtocol> {
    TestApp::builder("test-protocol")
        .config_source(environment.config())
        .directories(environment.directories())
        .scope_entry::<TestRequest, (TestHead,)>(READS_HEAD)
        .scope_entry::<TestRequest, ()>(READS_NOTHING)
        .with_component(Clock)
        .scope_entry::<TestRequest, (Arc<Clock>,)>(READS_CLOCK)
}

/// A singleton an entry injects.
struct Clock;

impl Component for Clock {
    type Handle = Arc<Self>;

    const ID: &'static str = "test-protocol-clock";
    const NAME: &'static str = "Clock";

    fn into_handle(self) -> Arc<Self> {
        Arc::new(self)
    }
}

async fn driver(environment: &TestEnvironment) -> (TestApp, TestDriver) {
    let app = builder(environment).build().await.expect("the app builds");
    let driver = TestDriver::new(app.runtime()).expect("the test scopes are declared");

    (app, driver)
}

fn original() -> TestHead {
    TestHead::new().with(TENANT, "original")
}

fn tenant(head: &TestHead) -> Option<String> {
    head.get(TENANT).map(str::to_owned)
}

#[tokio::test]
async fn a_call_sees_its_connections_peer_and_its_own_head() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let first = driver.connect().await.expect("the first connection opens");
    let second = driver.connect().await.expect("the second connection opens");

    let seen = first
        .request()
        .head(original())
        .call(|peer: TestPeer, head: TestHead| async move { ok((peer, tenant(&head))) })
        .await
        .expect("the call runs");
    let again = first
        .call(|peer: TestPeer| async move { ok(peer) })
        .await
        .expect("the second call runs");

    assert_eq!(seen, (first.peer().clone(), Some(String::from("original"))));
    assert_eq!(again, *first.peer(), "one connection keeps its peer");
    assert_ne!(first.peer(), second.peer(), "each connection has its own");
}

#[tokio::test]
async fn work_errors_and_scope_errors_stay_apart() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");

    let work = session
        .call(|_peer: TestPeer| async move { Err::<(), _>("rejected") })
        .await;
    let scope = session
        .request()
        .entry(upwell_core::namespaced_id!(EntryKey, "test/unknown"))
        .call(|_peer: TestPeer| async move { ok(()) })
        .await;

    assert!(matches!(work, Err(RunError::Work("rejected"))));
    assert!(
        matches!(scope, Err(RunError::Scope(_))),
        "the entry is unknown"
    );
}

#[tokio::test]
async fn an_entry_that_reads_the_head_copies_it_when_the_scope_opens() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let mut call = session.request().entry(READS_HEAD).head(original()).start();

    call.open().await.expect("the scope opens");
    call.head_mut().insert(TENANT, "rewritten");

    let head = call.inject::<TestHead>().await.expect("the head resolves");

    assert_eq!(call.captures(), 1);
    assert_eq!(tenant(&head).as_deref(), Some("original"));
}

#[tokio::test]
async fn an_undeclared_read_copies_the_head_when_it_first_reads() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let mut call = session
        .request()
        .entry(READS_NOTHING)
        .head(original())
        .start();

    call.open().await.expect("the scope opens");

    assert_eq!(call.captures(), 0, "the opening read nothing");

    call.head_mut().insert(TENANT, "rewritten");

    let head = call.inject::<TestHead>().await.expect("the head resolves");
    let again = call.inject::<TestHead>().await.expect("the head resolves");

    assert_eq!(call.captures(), 1, "the first read copied it, once");
    assert_eq!(tenant(&head).as_deref(), Some("rewritten"));
    assert_eq!(head, again);
}

#[tokio::test]
async fn a_handle_copies_the_head_when_it_is_handed_out() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let mut call = session.request().head(original()).start();

    call.handle().await.expect("the scope opens");
    call.head_mut().insert(TENANT, "rewritten");

    let head = call.inject::<TestHead>().await.expect("the head resolves");

    assert_eq!(call.captures(), 1);
    assert_eq!(tenant(&head).as_deref(), Some("original"));
}

#[tokio::test]
async fn entered_work_runs_in_the_request_scope_once_it_is_open() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let mut call = session.request().start();
    let scope = call.open().await.expect("the scope opens");

    let context = call
        .enter(async { InvocationContext::capture().expect("a context is entered") })
        .await;

    assert_eq!(scope.scope().id(), TestRequest::ID);
    assert!(context.is_scope(&scope));
}

#[tokio::test]
async fn calls_with_and_without_an_entry_run_as_the_test_target() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let target = || async {
        let context = InvocationContext::capture().expect("a context is entered");

        ok(context.target().downcast_ref::<TestTarget>().copied())
    };

    let without_entry = session.call(target).await.expect("the call runs");
    let with_entry = session
        .request()
        .entry(READS_NOTHING)
        .call(target)
        .await
        .expect("the entry runs");

    assert_eq!(without_entry, Some(TestTarget));
    assert_eq!(with_entry, Some(TestTarget));
}

#[tokio::test]
async fn an_entry_planning_nothing_reads_its_targets_without_opening_the_scope() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let (_app, driver) = driver(&environment).await;
    let session = driver.connect().await.expect("the connection opens");
    let mut call = session.request().entry(READS_CLOCK).start();

    call.inject::<Arc<Clock>>()
        .await
        .expect("the clock resolves");

    assert!(
        !call.is_open(),
        "the clock is a singleton, so nothing opened"
    );

    call.inject::<TestHead>().await.expect("the head resolves");

    assert!(
        call.is_open(),
        "the head is the request's, so its container opened"
    );
    assert_eq!(call.captures(), 1);
}

#[tokio::test]
async fn a_served_app_hands_out_connections_until_it_shuts_down() {
    let environment = TestEnvironment::new("upwell-test-protocol-");
    let app = builder(&environment).build().await.expect("the app builds");
    let server = TestProtocolServer::start(app).await;
    let session = server.connect().await;

    let peer = session
        .call(|peer: TestPeer| async move { ok(peer) })
        .await
        .expect("the call runs");

    assert_eq!(peer, *session.peer());

    server.shutdown([session]).await;
}
