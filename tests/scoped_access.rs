//! End-to-end tests for declared access to a request's scope from a singleton, and for carrying
//! the request's context into spawned work.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use upwell::context::{ContextError, Current, ScopedError};
use upwell::{component, methods};
use upwell_test_utils::protocol::{TestApp, TestProtocolServer, TestRequest, TestSession};
use upwell_test_utils::{deadline, ok};

/// Numbers handed out to [`Ticket`]s.
static ISSUED: AtomicUsize = AtomicUsize::new(0);

/// A request-scoped component numbered per request.
#[component(scope = TestRequest)]
struct Ticket {
    #[default]
    number: usize,
}

#[methods]
impl Ticket {
    #[init]
    async fn init() -> Self {
        Self {
            number: ISSUED.fetch_add(1, Ordering::Relaxed),
        }
    }
}

/// A singleton reading the request's ticket on each call.
#[component]
struct Desk {
    ticket: Current<Arc<Ticket>>,
}

impl Desk {
    async fn number(&self) -> Result<usize, ScopedError> {
        Ok(self.ticket.get().await?.number)
    }
}

/// What one call saw of its ticket.
struct Seen {
    /// The ticket the call injected.
    ticket: usize,
    /// The singleton desk's read in the handler.
    direct: usize,
    /// The desk's read from a carried tokio task.
    spawned: usize,
    /// The desk's read from a carried blocking task.
    blocking: usize,
    /// Whether a plain `tokio::spawn` saw no context.
    plain_saw_nothing: bool,
}

/// Reads the ticket in-line and from spawned work, in one call.
async fn seen(session: &TestSession) -> Seen {
    deadline(
        "seen call",
        session.call(|ticket: Arc<Ticket>, desk: Arc<Desk>| async move {
            let direct = desk.number().await.expect("the desk reads the ticket");
            let spawned_desk = Arc::clone(&desk);
            let spawned = upwell::context::tokio::spawn(async move { spawned_desk.number().await })
                .await
                .expect("the carried task completes")
                .expect("the carried task reads the ticket");
            let handle = tokio::runtime::Handle::current();
            let blocking =
                upwell::context::tokio::spawn_blocking(move || handle.block_on(desk.number()))
                    .await
                    .expect("the blocking task completes")
                    .expect("the blocking task reads the ticket");
            let plain = tokio::spawn(async { Current::<Arc<Ticket>>::new().get().await.err() })
                .await
                .expect("the plain task completes");

            ok(Seen {
                ticket: ticket.number,
                direct,
                spawned,
                blocking,
                plain_saw_nothing: matches!(
                    plain,
                    Some(ScopedError::Context(ContextError::OutsideContext))
                ),
            })
        }),
    )
    .await
    .expect("the seen call runs")
}

#[tokio::test]
async fn a_singleton_reads_each_requests_own_value_and_spawned_work_carries_it() {
    let app = TestApp::builder("test-scoped-access")
        .component::<Ticket>()
        .component::<Desk>()
        .build()
        .await
        .expect("app builds");
    let server = TestProtocolServer::start(app).await;
    let session = server.connect().await;

    let (first, second) = tokio::join!(seen(&session), seen(&session));

    for seen in [&first, &second] {
        assert_eq!(
            seen.direct, seen.ticket,
            "the singleton reads the request's ticket"
        );
        assert_eq!(
            seen.spawned, seen.ticket,
            "a carried task reads the same ticket"
        );
        assert_eq!(
            seen.blocking, seen.ticket,
            "a carried blocking task reads it too"
        );
        assert!(seen.plain_saw_nothing, "a plain spawn carries nothing");
    }

    assert_ne!(
        first.ticket, second.ticket,
        "each request has its own ticket"
    );

    server.shutdown([session]).await;
}
