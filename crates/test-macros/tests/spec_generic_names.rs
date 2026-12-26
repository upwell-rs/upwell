//! The names that the generated client of a generic spec leaves to the types and parameters of the
//! user.

#![cfg(all(feature = "server", feature = "client"))]

use upwell::spec::SpecClient as _;
use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::TestTransport;

/// Types and parameters with the usual names of the type parameters of a client and of a function
/// that a protocol writes.
#[test_spec]
pub trait NameApi<H: Send + 'static, Key: Send + 'static> {
    /// Takes a value of each.
    #[op]
    async fn name(&self, own: C, given: H, key: Key) -> C;
}

/// A type with the usual name of a transport's type parameter.
#[derive(Debug, PartialEq, Eq)]
pub struct C(pub u32);

#[tokio::test]
async fn types_and_parameters_have_the_usual_names_of_a_clients_parameters() {
    let client = NameApiClient::<u8, bool, _>::new(TestTransport::new());

    client.transport().reply(C(2));

    let named = client.name((C(1), 4, true)).await;

    assert_eq!(named.ok(), Some(C(2)));
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("name_api.name".to_owned(), (C(1), 4_u8, true)))
    );
}
