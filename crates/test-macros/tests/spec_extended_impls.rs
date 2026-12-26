//! An implementation of an extending spec whose type is not registered for the extended one: the
//! block compiles without the protocol's macro, and the catalog tells.

#![cfg(feature = "tooling")]

use std::sync::Arc;

use upwell::catalog;
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestTransport, with_session};

/// The health of a service.
#[test_spec]
trait HealthApi {
    /// Whether the service answers.
    #[op]
    async fn check(&self) -> bool;
}

/// A spec that extends another.
#[test_spec(extends(HealthApi))]
trait AdminApi: HealthApi {
    /// Resets the service.
    #[op]
    async fn reset(&self);
}

/// Implements both specs, and registers only the extending one.
struct Forgetful;

impl HealthApi for Forgetful {
    async fn check(&self) -> bool {
        true
    }
}

#[test_handlers]
impl AdminApi for Forgetful {
    async fn reset(&self) {}
}

/// Implements and registers both specs.
struct Complete;

#[test_handlers]
impl HealthApi for Complete {
    async fn check(&self) -> bool {
        true
    }
}

#[test_handlers]
impl AdminApi for Complete {
    async fn reset(&self) {}
}

/// Serves `implementation` in a fresh session.
async fn serve<T: Send + Sync + 'static>(implementation: T) {
    with_session("spec-extended", async |session| {
        TestTransport::serving(Arc::new(implementation), session);
    })
    .await;
}

#[test]
fn a_missing_base_implementation_is_listed() {
    let missing: Vec<_> = catalog::missing_extended_impls()
        .iter()
        .map(|it| (it.subject.name, it.spec.id, it.extended.id))
        .collect();

    assert_eq!(missing, [("Forgetful", "admin_api", "health_api")]);
}

#[tokio::test]
#[should_panic(expected = "its implementation of the extended spec `HealthApi` is not registered")]
async fn a_server_refuses_a_type_with_a_missing_base_implementation() {
    serve(Forgetful).await;
}

#[tokio::test]
async fn a_server_takes_a_type_that_is_registered_for_every_extended_spec() {
    serve(Complete).await;
}
