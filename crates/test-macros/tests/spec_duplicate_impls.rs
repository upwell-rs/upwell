//! Two implementations of one spec at the same address: both compile, and a server that would serve
//! both refuses to start.

#![cfg(all(feature = "tooling", feature = "server", feature = "client"))]

use std::sync::Arc;

use upwell::{SpecImplDescriptor, catalog};
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestSpecServer, with_session};

/// Pages of a fixed size.
#[test_spec]
trait PageApi<T: Send + 'static, const N: usize> {
    /// The size of a page of values like `item`.
    #[op]
    async fn size(&self, item: T) -> usize;
}

/// The health of a part of the program.
#[test_spec]
trait HealthApi {
    /// Whether the part answers.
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

/// Implements a generic spec for two arguments without addresses.
struct Twice;

#[test_handlers]
impl PageApi<u8, 2> for Twice {
    async fn size(&self, _item: u8) -> usize {
        2
    }
}

#[test_handlers]
impl PageApi<u16, { 1 + 2 }> for Twice {
    async fn size(&self, _item: u16) -> usize {
        3
    }
}

/// The users, at the address of the orders.
struct Users;

/// The orders.
struct Orders;

/// Implements the health of `$subject` at the address `parts`.
macro_rules! part {
    ($($subject:ty),+) => {
        $(
            #[test_handlers(id = "parts")]
            impl HealthApi for $subject {
                async fn check(&self) -> bool {
                    true
                }
            }
        )+
    };
}

part!(Users, Orders);

/// Registers the extending spec under an id and forgets the macro on the extended one.
struct Forgetful;

impl HealthApi for Forgetful {
    async fn check(&self) -> bool {
        true
    }
}

#[test_handlers(id = "admin")]
impl AdminApi for Forgetful {
    async fn reset(&self) {}
}

/// Runs `serve` with an empty server on a fresh session.
async fn with_server(serve: impl FnOnce(TestSpecServer) -> TestSpecServer) {
    with_session("spec-duplicates", async |session| {
        let _ = serve(TestSpecServer::new(session));
    })
    .await;
}

#[test]
fn the_catalog_lists_both_types_and_their_address() {
    let mut duplicates: Vec<_> = catalog::duplicate_spec_impls()
        .iter()
        .map(|it| {
            let mut subjects = [it.first.subject.name, it.second.subject.name];

            subjects.sort_unstable();

            (it.first.spec.name, subjects, it.first.address)
        })
        .collect();

    duplicates.sort_unstable();

    assert_eq!(
        duplicates,
        [
            ("HealthApi", ["Orders", "Users"], "parts"),
            ("PageApi", ["Twice", "Twice"], "page_api"),
        ]
    );
}

#[test]
fn the_catalog_has_the_address_of_an_implementation() {
    let addresses: Vec<_> = catalog::lookup::<Forgetful, SpecImplDescriptor>()
        .map(|implementation| (implementation.spec.id, implementation.address))
        .collect();

    assert_eq!(addresses, [("admin_api", "admin")]);
}

#[tokio::test]
async fn a_server_takes_one_implementation_at_an_address_that_another_type_has_too() {
    with_server(|server| server.serve(Arc::new(Users))).await;
}

#[tokio::test]
#[should_panic(expected = "are both registered at the address `parts`")]
async fn a_server_refuses_two_types_at_one_address() {
    with_server(|server| server.serve(Arc::new(Users)).serve(Arc::new(Orders))).await;
}

#[tokio::test]
#[should_panic(expected = "are both registered at the address `page_api`")]
async fn a_server_refuses_a_type_with_two_uses_of_a_generic_spec_at_one_address() {
    with_server(|server| server.serve(Arc::new(Twice))).await;
}

#[tokio::test]
#[should_panic(expected = "its implementation of the extended spec `HealthApi` is not registered")]
async fn a_server_refuses_a_missing_base_implementation_beside_an_address() {
    with_server(|server| server.serve(Arc::new(Forgetful))).await;
}
