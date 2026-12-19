//! End-to-end tests for the framework builtins, driven over the test protocol. A call injects
//! the seeded [`ShutdownHandle`] and completes, proving the builtin resolves through the
//! request scope chain.

use upwell::ShutdownHandle;
use upwell_test_utils::protocol::{TestApp as App, TestProtocolServer};
use upwell_test_utils::{deadline, ok};

async fn start() -> TestProtocolServer {
    let app = App::builder("builtins-test")
        .auto_discover()
        .build()
        .await
        .expect("build app");

    TestProtocolServer::start(app).await
}

#[tokio::test]
async fn handler_can_inject_shutdown_handle() {
    let server = start().await;
    let conn = server.connect().await;

    // Resolves the seeded `ShutdownHandle` from the call scope and echoes back a marker,
    // proving the builtin is injectable from inside a handler.
    let value = deadline(
        "ping call",
        conn.call(|_shutdown: ShutdownHandle| async move { ok(41u32 + 1) }),
    )
    .await
    .expect("call succeeds");

    assert_eq!(value, 42);

    server.shutdown([conn]).await;
}
