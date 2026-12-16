//! End-to-end tests for when a request captures its head into its scope, and which head each
//! reader sees, over the test protocol.
//!
//! Every request starts with the tenant `original`. Steps a test takes around the request's
//! scope stand in for middleware: they may rewrite the tenant, open the scope, or read a
//! component built on [`TestHead`] and report the tenant it saw.

mod copies;
mod order;
mod strict;

use std::sync::Arc;

use upwell::{AppBuilder, EntryKey, component, methods, namespaced_id};
use upwell_test_utils::protocol::{
    TestApp, TestCall, TestHead, TestProtocol, TestProtocolServer, TestRequest, TestSession,
};

/// The head value every test request carries and steps rewrite.
const TENANT: &str = "tenant";

/// A request declaring a read of the head through [`Reader`].
const DECLARED: EntryKey = namespaced_id!(EntryKey, "test/tenant.declared");

/// A request injecting only [`Unrelated`], which does not read the head.
const UNDECLARED: EntryKey = namespaced_id!(EntryKey, "test/tenant.undeclared");

/// A request-scoped component holding the tenant of the head it was built from.
#[component(scope = TestRequest)]
struct Reader {
    #[default]
    tenant: Option<String>,
}

#[methods]
impl Reader {
    #[init]
    async fn init(head: TestHead) -> Self {
        Self {
            tenant: tenant_of(&head),
        }
    }
}

/// A request-scoped component that does not read the head.
#[component(scope = TestRequest)]
struct Unrelated {}

fn tenant_of(head: &TestHead) -> Option<String> {
    head.get(TENANT).map(str::to_owned)
}

/// An application with both request-scoped components and both entries.
fn app() -> AppBuilder<TestProtocol> {
    TestApp::builder("test-request-seeds")
        .component::<Reader>()
        .component::<Unrelated>()
        .scope_entry::<TestRequest, (Arc<Reader>,)>(DECLARED)
        .scope_entry::<TestRequest, (Arc<Unrelated>,)>(UNDECLARED)
}

/// Serves `builder` and opens one connection on it.
async fn serve(builder: AppBuilder<TestProtocol>) -> (TestProtocolServer, TestSession) {
    let server = TestProtocolServer::start(builder.build().await.expect("app builds")).await;
    let session = server.connect().await;

    (server, session)
}

/// Starts a request with the original tenant, running `entry` when it names one.
fn request(session: &TestSession, entry: Option<EntryKey>) -> TestCall<'_> {
    let request = session
        .request()
        .head(TestHead::new().with(TENANT, "original"));

    match entry {
        Some(entry) => request.entry(entry).start(),
        None => request.start(),
    }
}

/// Rewrites the tenant to `rewritten`.
fn rewrite(call: &mut TestCall<'_>) {
    call.head_mut().insert(TENANT, "rewritten");
}

/// Opens the request scope through an injection that does not read the head.
async fn open_unrelated(call: &mut TestCall<'_>) {
    call.inject::<Arc<Unrelated>>()
        .await
        .expect("the step opens the request scope");
}

/// Opens the request scope through a handle.
async fn open_handle(call: &mut TestCall<'_>) {
    call.handle()
        .await
        .expect("the step opens the request scope");
}

/// The tenant the [`Reader`] the call injects holds.
async fn read_reader(call: &mut TestCall<'_>) -> Option<String> {
    call.inject::<Arc<Reader>>()
        .await
        .expect("the reader resolves")
        .tenant
        .clone()
}
