//! The client of a spec, through the test protocol's `#[test_spec]`: the calls it makes over a
//! transport, the clients of the specs it extends and the transports that can carry an operation.

use std::convert::Infallible;
use std::sync::Arc;

use health::{HealthApi as Probe, HealthApiClient as ProbeClient};
use upwell::spec::{CallableWith, Operation, SpecClient as _};
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestTransport, with_call};

/// The error of a ledger.
#[derive(Debug)]
pub struct LedgerFull;

/// A ledger.
#[test_spec]
pub trait LedgerApi {
    /// Records an amount and returns the new balance.
    #[op]
    async fn record(&self, amount: u32, note: String) -> Result<u32, LedgerFull>;
}

/// A spec that is reached by path.
pub mod health {
    use upwell_test_macros::test_spec;

    /// The health of a service.
    #[test_spec]
    pub trait HealthApi {
        /// Whether the service answers.
        #[op]
        async fn check(&self) -> bool;
    }
}

/// A spec that extends another one.
#[test_spec(extends(health::HealthApi))]
pub trait AuditApi: health::HealthApi {
    #[op]
    async fn audit(&self) -> u32;
}

/// A spec that extends a spec with an extended spec, and one under another name.
#[test_spec(extends(AuditApi, Probe))]
pub trait AdminApi: AuditApi + Probe {
    #[op]
    async fn restart(&self);
}

/// A spec with its own service name and an operation that no client calls.
#[test_spec(service = "store")]
pub trait StoreApi {
    /// Reads a value.
    #[op]
    async fn read(&self) -> u32;

    /// Compacts the store.
    #[server_only]
    async fn compact(&self) -> u32;
}

/// A store with a fixed value.
struct Store;

#[test_handlers]
impl StoreApi for Store {
    async fn read(&self) -> u32 {
        7
    }

    async fn compact(&self) -> u32 {
        3
    }
}

/// A spec with a type that has the usual name of a holder's type parameter.
pub mod holder {
    use upwell_test_macros::test_spec;

    /// A height.
    #[derive(Debug, PartialEq, Eq)]
    pub struct H(pub u32);

    /// Heights.
    #[test_spec]
    pub trait HeightApi {
        /// Raises a height.
        #[op]
        async fn raise(&self, height: H) -> H;

        /// Checks a height, which is the error if it is too low.
        #[op]
        async fn check(&self, height: H) -> Result<(), H>;
    }
}

/// Is implemented twice for a type that is `Clone`, which leaves `_` in `NotClone<_>` open.
trait NotClone<Reason> {
    /// Compiles only for a type that is not `Clone`.
    fn assert() {}
}

impl<T> NotClone<()> for T {}

impl<T: Clone> NotClone<u8> for T {}

/// Is implemented twice for an operation that is callable over the test transport, which leaves `_`
/// in `NotCallable<_>` open.
trait NotCallable<Reason> {
    /// Compiles only for an operation that is not callable.
    fn assert() {}
}

impl<T> NotCallable<()> for T {}

impl<T: CallableWith<TestTransport>> NotCallable<u8> for T {}

/// Has the name of a server-only operation, so a call reaches it only when the client has no
/// method of that name.
trait NoClientMethod {
    /// Stands for the absent client method.
    fn compact(&self) -> &'static str {
        "absent"
    }
}

impl<C> NoClientMethod for StoreApiClient<C> {}

/// The name of the operation, for any transport that can carry it.
fn carried_name<C>() -> &'static str
where
    ledger_api::Record: CallableWith<C>,
{
    ledger_api::Record::NAME
}

#[test]
fn an_operation_is_callable_with_a_transport_that_has_its_capability() {
    assert_eq!(carried_name::<TestTransport>(), "record");
}

#[tokio::test]
async fn an_operation_without_a_client_has_no_client_method() {
    let client = StoreApiClient::new(TestTransport::new());
    let ops = store_api::SPEC.ops.iter().map(|op| op.name);
    let route = <Store as StoreApi>::__UPWELL_ROUTES
        .iter()
        .find(|route| route.name() == store_api::Compact::NAME)
        .expect("the operation has a route");

    <store_api::Compact as NotCallable<_>>::assert();

    with_call("server-only", async |mut call| {
        let answer = route
            .call::<_, u32, Infallible>(&Store, &mut call, ())
            .await;

        assert_eq!(answer, Ok(Ok(3)));
    })
    .await;

    assert_eq!(client.compact(), "absent");
    assert_eq!(ops.collect::<Vec<_>>(), ["read", "compact"]);
}

#[tokio::test]
async fn an_argument_of_the_protocol_reaches_its_operations() {
    let client = StoreApiClient::new(TestTransport::new());

    client.transport().reply(7_u32);

    let value = client.read(()).await;
    let (path, _) = client.transport().take_sent().expect("the call was sent");

    assert_eq!(value.expect("a reply is queued"), 7);
    assert_eq!(path, "store.read");
}

#[tokio::test]
async fn the_client_calls_the_operation_over_its_transport() {
    let client = LedgerApiClient::new(TestTransport::new());

    client.transport().reply(8_u32);

    let balance = client.record((3, "rent".to_owned())).await;
    let (path, request) = client
        .transport()
        .take_sent_as::<(u32, String)>()
        .expect("the call was sent");

    assert_eq!(balance.expect("a reply is queued"), 8);
    assert_eq!(path, ledger_api::Record::PATH);
    assert_eq!(request, (3, "rent".to_owned()));
}

#[tokio::test]
async fn an_accessor_calls_the_extended_spec_over_the_same_transport() {
    let client = AdminApiClient::new(TestTransport::new());
    let transport = client.transport();

    <TestTransport as NotClone<_>>::assert();

    transport.reply(true);
    transport.reply(4_u32);
    transport.reply(false);

    let probed = client.probe().check(()).await;
    let audited = client.audit_api().audit(()).await;
    let nested = client.audit_api().health_api().check(()).await;
    let paths: Vec<String> = std::iter::from_fn(|| transport.take_sent())
        .map(|(path, _)| path)
        .collect();

    assert!(probed.expect("a reply is queued"));
    assert_eq!(audited.expect("a reply is queued"), 4);
    assert!(!nested.expect("a reply is queued"));
    assert_eq!(
        paths,
        [
            health::health_api::Check::PATH,
            audit_api::Audit::PATH,
            health::health_api::Check::PATH
        ]
    );
}

#[test]
fn an_accessor_borrows_the_transport_of_its_client() {
    let client = AuditApiClient::new(TestTransport::new());

    assert!(std::ptr::eq(
        client.health_api().transport(),
        client.transport()
    ));
}

#[tokio::test]
async fn the_client_of_a_nested_accessor_outlives_the_client_between() {
    let client = AdminApiClient::new(TestTransport::new());
    let health = client.audit_api().health_api();

    client.transport().reply(true);

    let answered = health.check(()).await;

    assert!(answered.expect("a reply is queued"));
    assert!(std::ptr::eq(health.transport(), client.transport()));
}

#[tokio::test]
async fn a_type_named_like_a_type_parameter_is_carried() {
    let client = holder::HeightApiClient::new(TestTransport::new());

    client.transport().reply(holder::H(4));
    client.transport().reply(());

    let raised = client.raise((holder::H(3),)).await;
    let checked = client.check((holder::H(4),)).await;
    let (_, request) = client
        .transport()
        .take_sent_as::<(holder::H,)>()
        .expect("the call was sent");

    assert_eq!(raised.expect("a reply is queued"), holder::H(4));
    assert!(checked.is_ok());
    assert_eq!(request, (holder::H(3),));
}

#[tokio::test]
async fn a_client_over_another_holder_calls_operations_and_lends_its_transport() {
    let transport = Arc::new(TestTransport::new());
    let client = AuditApiClient::<TestTransport, _>::over(Arc::clone(&transport));
    let borrowed = AuditApiClient::<TestTransport, &TestTransport>::over(client.transport());

    transport.reply(4_u32);
    transport.reply(true);

    let audited = client.audit(()).await;
    let checked = borrowed.health_api().check(()).await;

    assert_eq!(audited.expect("a reply is queued"), 4);
    assert!(checked.expect("a reply is queued"));
}
