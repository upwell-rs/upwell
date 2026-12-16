//! End-to-end tests for `deny_unplanned`: a request scope opened for an entry builds on demand
//! only what the entry declares.
//!
//! A step a test takes around the request stands in for path middleware: it extracts a
//! request-scoped component from the entry's request scope. On an entry that injects that
//! component the extraction is declared; on an entry that injects nothing it is drift, which an
//! app built with `deny_unplanned` rejects and any other app builds on demand.

use std::sync::Arc;

use upwell::{EntryKey, UnplannedConstruction, component, methods, namespaced_id};
use upwell_test_utils::protocol::{
    TestApp, TestHead, TestProtocolServer, TestRequest, TestSession,
};

/// An entry injecting [`Audit`].
const DECLARED: EntryKey = namespaced_id!(EntryKey, "test/audit.declared");

/// An entry injecting nothing.
const DRIFT: EntryKey = namespaced_id!(EntryKey, "test/audit.drift");

/// A request-scoped component the declared entry injects.
#[component(scope = TestRequest)]
struct Audit {}

#[methods]
impl Audit {
    #[init]
    async fn init(_head: TestHead) -> Self {
        Self {}
    }
}

/// Serves an app building undeclared components on demand as `unplanned` allows, and opens one
/// connection on it.
async fn serve(unplanned: UnplannedConstruction) -> (TestProtocolServer, TestSession) {
    let builder = TestApp::builder("test-strict")
        .component::<Audit>()
        .scope_entry::<TestRequest, (Arc<Audit>,)>(DECLARED)
        .scope_entry::<TestRequest, ()>(DRIFT);
    let builder = match unplanned {
        UnplannedConstruction::Allow => builder,
        UnplannedConstruction::Deny => builder.deny_unplanned(),
        _ => builder,
    };
    let app = builder.build().await.expect("app builds");
    let server = TestProtocolServer::start(app).await;
    let session = server.connect().await;

    (server, session)
}

/// Whether the middleware step extracting [`Audit`] from the request scope of `entry` succeeds.
async fn extracts_audit(session: &TestSession, entry: EntryKey) -> bool {
    session
        .request()
        .entry(entry)
        .start()
        .inject::<Arc<Audit>>()
        .await
        .is_ok()
}

#[tokio::test]
async fn a_strict_app_builds_only_what_an_entry_declares() {
    let (server, session) = serve(UnplannedConstruction::Deny).await;

    let declared = extracts_audit(&session, DECLARED).await;
    let drift = extracts_audit(&session, DRIFT).await;

    assert!(declared);
    assert!(
        !drift,
        "middleware reading a component the entry does not declare is rejected"
    );

    server.shutdown([session]).await;
}

#[tokio::test]
async fn other_apps_build_undeclared_components_on_demand() {
    let (server, session) = serve(UnplannedConstruction::Allow).await;

    let drift = extracts_audit(&session, DRIFT).await;

    assert!(drift);

    server.shutdown([session]).await;
}
