//! A request scope none of whose components captures it is built without a resolver slot,
//! and still hands request-time handles a slot onto the built scope.

use std::sync::Arc;

use upwell::{Lazy, component};
use upwell_test_utils::protocol::{TestApp, TestProtocolServer, TestRequest};
use upwell_test_utils::{deadline, ok};

/// A request-scoped component with only eager fields, so its scope captures nothing.
#[component(scope = TestRequest)]
struct Plain {
    #[default]
    id: u64,
}

#[tokio::test]
async fn a_lazy_handle_injected_after_a_non_capturing_build_resolves() {
    let app = TestApp::builder("scope-capture-test")
        .auto_discover()
        .build()
        .await
        .expect("build app");
    let server = TestProtocolServer::start(app).await;
    let conn = server.connect().await;
    // Resolves the request component through a lazy handle injected after the scope is built.
    let resolved = deadline(
        "lazy call",
        conn.call(|plain: Lazy<Arc<Plain>>| async move {
            ok(plain.get_or_create().await.is_ok_and(|plain| plain.id == 0))
        }),
    )
    .await
    .expect("lazy call runs");

    assert!(resolved, "the built scope's slot resolves the lazy handle");

    server.shutdown([conn]).await;
}
