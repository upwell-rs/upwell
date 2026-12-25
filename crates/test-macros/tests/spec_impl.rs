//! Implementations of specs that `#[test_handlers]` registers, called by generated clients over a
//! transport that finds them through their registration.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use upwell::client::ClientError;
use upwell::spec::SpecClient as _;
use upwell::{Startup, component, methods};
use upwell_test_macros::test_handlers;
use upwell_test_utils::protocol::TestHead;
use upwell_test_utils::protocol::spec::{
    TestDispatchError, TestSpecCall, TestTransport, with_session,
};

/// The specs under test, in a module so that the implementations name them by path.
mod specs {
    use upwell_test_macros::test_spec;

    /// The error of a ledger.
    #[derive(Debug, PartialEq, Eq)]
    pub struct LedgerFull;

    /// A spec with a required and a provided operation.
    #[test_spec]
    pub trait LedgerApi {
        /// Records an amount and returns the new balance.
        async fn record(&self, amount: u32, note: String) -> Result<u32, LedgerFull>;

        /// Describes the ledger.
        async fn describe(&self) -> String {
            "a ledger".to_owned()
        }
    }

    /// The health of a service.
    #[test_spec]
    pub trait HealthApi {
        /// Whether the service answers.
        async fn check(&self) -> bool;
    }

    /// A spec that extends another and has an operation of the same name.
    #[test_spec(extends(HealthApi))]
    pub trait AdminApi: HealthApi {
        /// Who checks the service.
        async fn check(&self) -> &'static str;
    }
}

use specs::{AdminApi, AdminApiClient, HealthApi, HealthApiClient, LedgerApiClient, LedgerFull};

/// A component with two specs, a constructor in a `#[methods]` block and a startup hook in an
/// inherent block of the protocol.
#[component]
struct Ledger {
    #[default]
    balance: AtomicU32,
}

#[methods]
impl Ledger {
    #[init]
    fn open() -> Self {
        Self {
            balance: AtomicU32::new(0),
        }
    }
}

#[test_handlers]
impl Ledger {
    #[hook(Startup)]
    async fn load(&self) {
        self.balance.store(10, Ordering::Relaxed);
    }
}

#[test_handlers]
impl specs::LedgerApi for Ledger {
    async fn record(&self, amount: u32, note: String) -> Result<u32, LedgerFull> {
        if note.is_empty() {
            return Err(LedgerFull);
        }

        Ok(self.balance.fetch_add(amount, Ordering::Relaxed) + amount)
    }
}

#[test_handlers]
impl HealthApi for Ledger {
    async fn check(&self) -> bool {
        self.balance.load(Ordering::Relaxed) > 0
    }
}

/// Implements a spec and the spec it extends, and answers one operation from the call context.
struct Admin;

#[test_handlers]
impl HealthApi for Admin {
    async fn check(&self) -> bool {
        false
    }
}

#[test_handlers]
impl AdminApi for Admin {
    async fn check(&self) -> &'static str {
        "called directly"
    }

    async fn __upwell_call_check(&self, cx: &mut TestSpecCall) -> &'static str {
        match cx.scope().extract::<TestHead>().await {
            Ok(_) => "called in a request scope",
            Err(_) => "called without a head",
        }
    }
}

/// Implements a spec without registering it, since the registered block is compiled out.
struct Unregistered;

impl HealthApi for Unregistered {
    async fn check(&self) -> bool {
        true
    }
}

#[test_handlers]
#[cfg(any())]
impl HealthApi for Unregistered {}

/// Implemented by a `macro_rules!` that takes its self types as `ty` fragments.
struct Database;

/// The second type of the same invocation.
struct Cache;

macro_rules! healthy {
    ($($t:ty),*) => {
        $(
            #[test_handlers]
            impl HealthApi for $t {
                async fn check(&self) -> bool {
                    true
                }
            }
        )*
    };
}

healthy!(Database, Cache);

/// A spec whose trait has the name of another spec's.
mod probes {
    use upwell_test_macros::test_spec;

    /// The health of a probe.
    #[test_spec]
    pub trait HealthApi {
        /// Whether the probe answers.
        async fn check(&self) -> bool;
    }
}

/// Implements two specs whose operations have the same path.
struct Probed;

#[test_handlers]
impl HealthApi for Probed {
    async fn check(&self) -> bool {
        true
    }
}

#[test_handlers]
impl probes::HealthApi for Probed {
    async fn check(&self) -> bool {
        false
    }
}

/// Runs `check` with a client of `HealthApi` that `implementation` serves in a fresh session.
async fn with_health_client<T>(
    implementation: T,
    check: impl AsyncFnOnce(HealthApiClient<TestTransport>),
) where
    T: Send + Sync + 'static,
{
    with_session("spec-impl", async |session| {
        let transport = TestTransport::serving(Arc::new(implementation), session);

        check(HealthApiClient::new(transport)).await;
    })
    .await;
}

/// Runs `check` with why the call of `HealthApi.check` on `implementation` got no answer.
async fn with_refused_check<T>(implementation: T, check: impl FnOnce(&TestDispatchError))
where
    T: Send + Sync + 'static,
{
    with_health_client(implementation, async |client| {
        let error = client.check(()).await.expect_err("the call gets no answer");
        let cause = error
            .source()
            .and_then(Error::source)
            .and_then(|cause| cause.downcast_ref::<TestDispatchError>())
            .expect("the transport says why");

        check(cause);
    })
    .await;
}

/// Asserts that `implementation` answers a call of `HealthApi.check` with being healthy.
async fn assert_answers_healthy<T>(implementation: T)
where
    T: Send + Sync + 'static,
{
    with_health_client(implementation, async |client| {
        assert!(client.check(()).await.expect("the implementation answers"));
    })
    .await;
}

/// Runs `check` with a transport to the [`Ledger`] of a fresh application.
async fn with_ledger(check: impl AsyncFnOnce(TestTransport)) {
    with_session("spec-impl", async |session| {
        let ledger = session
            .scope()
            .container()
            .extract::<Arc<Ledger>>()
            .await
            .expect("the ledger is built");

        check(TestTransport::serving(ledger, session)).await;
    })
    .await;
}

#[tokio::test]
async fn a_client_call_reaches_the_registered_implementation() {
    with_ledger(async |transport| {
        let client = LedgerApiClient::new(transport);
        let first = client.record((3, "rent".to_owned())).await;
        let second = client.record((4, "food".to_owned())).await;

        assert_eq!(first.expect("the ledger answers"), 13);
        assert_eq!(second.expect("the ledger answers"), 17);
    })
    .await;
}

#[tokio::test]
async fn a_provided_operation_is_registered_without_being_in_the_block() {
    with_ledger(async |transport| {
        let client = LedgerApiClient::new(transport);
        let described = client.describe(()).await;

        assert_eq!(described.expect("the ledger answers"), "a ledger");
    })
    .await;
}

#[tokio::test]
async fn an_error_of_the_implementation_reaches_the_caller() {
    with_ledger(async |transport| {
        let client = LedgerApiClient::new(transport);
        let refused = client.record((3, String::new())).await;
        let Err(ClientError::Remote(body)) = refused else {
            panic!("the ledger refuses an entry without a note");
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
async fn a_second_spec_and_the_hook_of_a_component_share_its_state() {
    with_ledger(async |transport| {
        let client = HealthApiClient::new(transport);
        let healthy = client.check(()).await;

        assert!(healthy.expect("the ledger answers"));
    })
    .await;
}

#[tokio::test]
async fn an_extending_spec_is_called_through_its_own_bridge() {
    with_session("spec-impl", async |session| {
        let client = AdminApiClient::new(TestTransport::serving(Arc::new(Admin), session));
        let admin = client.check(()).await;
        let health = client.health_api().check(()).await;

        assert_eq!(
            admin.expect("the admin answers"),
            "called in a request scope"
        );
        assert!(!health.expect("the admin answers"));
    })
    .await;
}

#[tokio::test]
async fn an_implementation_for_a_type_fragment_of_a_macro_is_registered() {
    assert_answers_healthy(Database).await;
    assert_answers_healthy(Cache).await;
}

#[tokio::test]
async fn an_implementation_without_a_registration_is_not_found() {
    with_refused_check(Unregistered, |cause| {
        assert!(matches!(
            cause,
            TestDispatchError::UnknownPath(path) if path == "HealthApi.check"
        ));
    })
    .await;
}

#[tokio::test]
async fn a_path_that_two_specs_share_is_not_dispatched() {
    with_refused_check(Probed, |cause| {
        assert!(matches!(
            cause,
            TestDispatchError::AmbiguousPath(path) if path == "HealthApi.check"
        ));
    })
    .await;
}

#[cfg(feature = "tooling")]
#[test]
fn the_catalog_lists_the_specs_of_a_type_beside_its_other_descriptors() {
    use upwell::{SpecImplDescriptor, catalog};

    let mut kinds: Vec<_> = catalog::of::<Ledger>()
        .map(|entry| entry.kind.name)
        .collect();
    let mut specs: Vec<_> = catalog::lookup::<Ledger, SpecImplDescriptor>()
        .map(|implementation| {
            let source = implementation.source.map(|source| source.item);

            (implementation.spec.id, implementation.subject.name, source)
        })
        .collect();

    kinds.sort_unstable();
    specs.sort_unstable();

    assert_eq!(
        kinds,
        ["component", "factory", "hook", "spec_impl", "spec_impl"]
    );
    assert_eq!(
        specs,
        [
            ("health_api", "Ledger", Some("Ledger")),
            ("ledger_api", "Ledger", Some("Ledger")),
        ]
    );
}

#[cfg(feature = "tooling")]
#[test]
fn every_spec_entry_has_its_implementation_as_contributor() {
    use upwell::{SpecImplDescriptor, UpwellDescriptor as _, catalog};

    let mut contributors: Vec<_> = catalog::of::<Ledger>()
        .filter(|entry| entry.kind.name == SpecImplDescriptor::KIND)
        .filter_map(|entry| entry.contributor)
        .map(|contributor| (contributor.location, contributor.module_path))
        .collect();
    let mut implementations: Vec<_> = catalog::lookup::<Ledger, SpecImplDescriptor>()
        .filter_map(|implementation| implementation.source)
        .map(|source| (source.location, source.module_path))
        .collect();

    contributors.sort_by_key(|(location, _)| location.line);
    implementations.sort_by_key(|(location, _)| location.line);

    assert_eq!(contributors.len(), 2);
    assert_eq!(contributors, implementations);

    for (location, module_path) in contributors {
        assert_eq!(location.file, file!());
        assert_eq!(module_path, module_path!());
    }
}
