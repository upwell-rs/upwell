//! Operations whose implementation has context parameters, called through the transport and
//! directly.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use upwell::component;
use upwell::spec::SpecClient as _;
use upwell_test_macros::test_handlers;
use upwell_test_utils::protocol::spec::{
    Inject, TestDispatchError, TestSpecCall, TestTransport, with_call, with_session,
};
use upwell_test_utils::protocol::{TestPeer, TestRequest, TestSession};

/// The specs under test, which know nothing of their implementation's context parameters.
mod specs {
    use upwell_test_macros::test_spec;

    /// The error of a ledger.
    #[derive(Debug, PartialEq, Eq)]
    pub struct LedgerFull;

    /// A spec whose operations need the call they are made in.
    #[test_spec]
    pub trait LedgerApi {
        /// Records an amount and says who did.
        #[op]
        async fn record(&self, amount: u32, note: (u32, u32)) -> Result<String, LedgerFull>;

        /// Records an amount of one through [`record`](Self::record).
        #[op]
        async fn record_one(&self) -> Result<String, LedgerFull>;

        /// Reads a value that nothing provides.
        #[op]
        async fn unprovided(&self) -> u32;

        /// The number of operations that ran.
        #[op]
        async fn count(&self) -> u32;
    }

    /// A spec with an operation of the same name.
    #[test_spec]
    pub trait AuditApi {
        /// The peer whose calls are audited.
        #[op]
        async fn record(&self) -> u64;
    }
}

use specs::{AuditApi, AuditApiClient, LedgerApi, LedgerApiClient, LedgerFull};

/// What one request does, built in its scope.
#[component(scope = TestRequest)]
struct RequestAudit {
    peer: TestPeer,
    #[default]
    entries: AtomicU32,
}

/// A trait that no component provides.
trait Unprovided: Send + Sync {}

/// Implements two specs with context parameters in every form.
#[derive(Default)]
struct Ledger {
    count: AtomicU32,
}

#[test_handlers]
impl specs::LedgerApi for Ledger {
    /// Refuses an amount of zero.
    async fn record(
        &self,
        amount: u32,
        (left, mut right): (u32, u32),
        Inject(audit): Inject<Arc<RequestAudit>>,
        #[context] cx: TestPeer,
    ) -> Result<String, LedgerFull> {
        if amount == 0 {
            return Err(LedgerFull);
        }

        right += self.count.fetch_add(1, Ordering::Relaxed);

        let entry = audit.entries.fetch_add(1, Ordering::Relaxed);

        assert_eq!(audit.peer, cx, "both values are of the same connection");

        Ok(format!("{amount} {left} {right} #{entry}"))
    }

    async fn record_one(&self, #[context] audit: Arc<RequestAudit>) -> Result<String, LedgerFull> {
        audit.entries.fetch_add(10, Ordering::Relaxed);

        LedgerApi::record(self, 1, (2, 3)).await
    }

    async fn unprovided(&self, #[context] value: Arc<dyn Unprovided>) -> u32 {
        let _ = value;

        self.count.fetch_add(1, Ordering::Relaxed)
    }

    async fn count(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }
}

#[test_handlers]
impl AuditApi for Ledger {
    async fn record(&self, Inject(peer): Inject<TestPeer>) -> u64 {
        peer.id
    }
}

/// A client of a fresh [`Ledger`] that is served on `session`.
fn served(session: TestSession) -> LedgerApiClient<TestTransport> {
    LedgerApiClient::new(TestTransport::serving(Arc::new(Ledger::default()), session))
}

#[tokio::test]
async fn a_call_and_a_direct_call_in_an_invocation_give_the_same_result() {
    with_session("spec-context", async |session| {
        let direct = session
            .call(|| async {
                Ok::<_, LedgerFull>(LedgerApi::record(&Ledger::default(), 5, (6, 7)).await)
            })
            .await
            .expect("the request runs");
        let routed = served(session).record((5, (6, 7))).await;

        assert_eq!(direct.as_deref(), Ok("5 6 7 #0"));
        assert_eq!(routed.ok(), direct.ok());
    })
    .await;
}

#[tokio::test]
async fn an_error_of_a_split_method_reaches_the_caller() {
    with_session("spec-context", async |session| {
        let client = served(session);
        let error = client
            .record((0, (0, 0)))
            .await
            .expect_err("the ledger refuses an amount of zero");
        let upwell::client::ClientError::Remote(body) = error else {
            panic!("the operation answered with its own error");
        };

        assert_eq!(
            body.into_deserialized(client.transport())
                .expect("the body is the operation's error"),
            LedgerFull
        );
    })
    .await;
}

#[tokio::test]
async fn a_direct_call_in_a_routed_operation_shares_its_request_scope() {
    with_session("spec-context", async |session| {
        let recorded = served(session).record_one(()).await;

        assert_eq!(recorded.expect("the ledger answers"), "1 2 3 #10");
    })
    .await;
}

#[tokio::test]
async fn an_inherent_function_of_the_name_of_a_hidden_body_does_not_replace_it() {
    with_session("spec-context", async |session| {
        let direct = session
            .call(|| async { Ok::<_, LedgerFull>(LedgerApi::record_one(&Ledger::default()).await) })
            .await
            .expect("the request runs");

        assert_eq!(direct.as_deref(), Ok("1 2 3 #10"));
    })
    .await;
}

#[tokio::test]
async fn a_route_called_by_hand_binds_its_direct_calls_to_the_request_of_the_call() {
    with_call("spec-context", async |mut cx| {
        let route = <Ledger as LedgerApi>::__UPWELL_ROUTES
            .iter()
            .find(|route| route.name() == "record_one")
            .expect("the operation has a route");
        let recorded = route
            .call::<_, String, LedgerFull>(&Ledger::default(), &mut cx, ())
            .await
            .expect("the request fits the operation");

        assert_eq!(recorded.as_deref(), Ok("1 2 3 #10"));
    })
    .await;
}

#[tokio::test]
async fn specs_with_an_operation_of_the_same_name_split_beside_each_other() {
    with_session("spec-context", async |session| {
        let peer = session.peer().id;
        let transport = TestTransport::serving(Arc::new(Ledger::default()), session);
        let audited = AuditApiClient::new(transport).record(()).await;

        assert_eq!(audited.expect("the ledger answers"), peer);
    })
    .await;
}

#[tokio::test]
async fn a_bridge_reads_only_the_call_context() {
    with_session("spec-context", async |session| {
        let mut cx = TestSpecCall::open(&session)
            .await
            .expect("the call's scope opens");
        let peer = AuditApi::__upwell_call_record(&Ledger::default(), &mut cx).await;

        assert_eq!(peer, session.peer().id);
    })
    .await;
}

#[tokio::test]
#[should_panic(expected = "a context parameter did not resolve and no dispatcher listens: ")]
async fn a_bridge_without_a_dispatcher_panics_when_a_context_parameter_does_not_resolve() {
    with_call("spec-context", async |mut cx| {
        LedgerApi::__upwell_call_unprovided(&Ledger::default(), &mut cx).await;
    })
    .await;
}

#[tokio::test]
async fn a_context_parameter_that_does_not_resolve_ends_the_call_before_the_body() {
    with_session("spec-context", async |session| {
        let client = served(session);
        let error = client
            .unprovided(())
            .await
            .expect_err("nothing provides the value");
        let cause = error
            .source()
            .and_then(Error::source)
            .and_then(|cause| cause.downcast_ref::<TestDispatchError>());
        let count = client.count(()).await;

        assert!(matches!(cause, Some(TestDispatchError::Context(_))));
        assert_eq!(count.expect("the ledger answers"), 0);
    })
    .await;
}

#[tokio::test]
#[should_panic(
    expected = "`LedgerApi::record` was called directly, but its context parameters (`audit`, `cx`) \
                did not resolve from the current invocation; call it inside an invocation"
)]
async fn a_direct_call_outside_an_invocation_names_the_method_and_its_context_parameters() {
    let _ = LedgerApi::record(&Ledger::default(), 1, (2, 3)).await;
}

/// Inherent functions with the names of the hidden bodies, which the bodies must win over.
#[allow(dead_code, reason = "nothing may call them")]
impl Ledger {
    async fn __upwell_impl_record_one(
        &self,
        _audit: Arc<RequestAudit>,
    ) -> Result<String, LedgerFull> {
        Ok("inherent".to_owned())
    }
}
