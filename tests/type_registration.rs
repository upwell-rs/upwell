//! Type-based registration: an application assembled purely from `.component::<T>()` and
//! `.entry::<E>()` (no `auto_discover()`), proving the `Descriptor<D>` connection registers a
//! component's factory and an entry's descriptor from the type alone. A component whose
//! methods are split across two `impl` blocks still registers once.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use upwell::{AppError, Startup, component, entry, methods};
use upwell_test_utils::protocol::{TestApp as App, TestProtocolServer, TestRequest};
use upwell_test_utils::{deadline, ok};

/// A component whose methods come from two separate `impl` blocks. Each block registers a
/// startup hook that bumps its own counter, so a block that contributes nothing is visible.
#[component]
struct TypedSvc {
    #[default]
    first_started: AtomicUsize,
    #[default]
    second_started: AtomicUsize,
}

#[methods]
impl TypedSvc {
    /// First block.
    fn increment(&self, n: u32) -> u32 {
        n + 1
    }

    /// Registered by the first block.
    #[hook(Startup)]
    async fn first_startup(&self) -> Result<(), AppError> {
        self.first_started.fetch_add(1, Ordering::SeqCst);

        Ok(())
    }
}

#[methods]
impl TypedSvc {
    /// Second block on the same type.
    fn double(&self, n: u32) -> u32 {
        n * 2
    }

    /// Registered by the second block.
    #[hook(Startup)]
    async fn second_startup(&self) -> Result<(), AppError> {
        self.second_started.fetch_add(1, Ordering::SeqCst);

        Ok(())
    }
}

/// An entry registered by its marker type alone.
#[entry(scope = TestRequest)]
async fn typed_increment(_svc: Arc<TypedSvc>) {}

/// A second entry registered by its marker type alone.
#[entry(scope = TestRequest)]
async fn typed_double(_svc: Arc<TypedSvc>) {}

/// The app without `auto_discover()`: the component, its factory and both entries come from the
/// type alone.
fn builder() -> upwell::AppBuilder<upwell_test_utils::protocol::TestProtocol> {
    App::builder("test")
        .component::<TypedSvc>()
        .entry::<TypedIncrement>()
        .entry::<TypedDouble>()
}

#[tokio::test]
async fn component_by_type_registers_all_method_blocks() {
    let app = builder().build().await.expect("build app");
    let svc = app.container().get::<TypedSvc>().expect("component built");
    let server = TestProtocolServer::start(app).await;
    let conn = server.connect().await;

    let first = deadline(
        "increment call",
        conn.call(|svc: Arc<TypedSvc>| async move { ok(svc.increment(10)) }),
    )
    .await
    .expect("increment call succeeds");

    assert_eq!(first, 11, "first block");

    let second = deadline(
        "double call",
        conn.call(|svc: Arc<TypedSvc>| async move { ok(svc.double(10)) }),
    )
    .await
    .expect("double call succeeds");

    assert_eq!(second, 20, "second block");
    assert_eq!(
        svc.first_started.load(Ordering::SeqCst),
        1,
        "first block's startup hook registered"
    );
    assert_eq!(
        svc.second_started.load(Ordering::SeqCst),
        1,
        "second block's startup hook registered"
    );

    server.shutdown([conn]).await;
}

#[test]
fn entries_by_type_register_without_discovery() {
    let prepared = builder().prepare().expect("app prepares");
    let keys = prepared
        .entries()
        .entries()
        .iter()
        .map(|entry| entry.key.as_str())
        .collect::<Vec<_>>();

    assert_eq!(keys, ["app/typed_double", "app/typed_increment"]);
}
