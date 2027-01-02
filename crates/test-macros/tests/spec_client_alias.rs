//! The clients that `client = ..` generates at the implementations of a spec.

#![cfg(all(feature = "server", feature = "client"))]

use std::sync::Arc;

use upwell::spec::SpecClient as _;
use upwell_test_macros::test_handlers;
use upwell_test_utils::protocol::spec::{TestSpecServer, TestTransport, with_session};

/// The specs under test, in a module so that the implementations name them by path.
mod specs {
    use upwell_test_macros::test_spec;

    /// The shape of an API that stores values.
    #[test_spec]
    pub trait Crud<T: Send + 'static> {
        /// Stores a value and says where.
        #[op]
        async fn create(&self, item: T) -> String;
    }

    /// The health of a part of the program.
    #[test_spec]
    pub trait HealthApi {
        /// The part that answers.
        #[op]
        async fn check(&self) -> String;
    }

    /// The former health of a part of the program.
    #[deprecated = "use `HealthApi`"]
    #[test_spec]
    pub trait PingApi {
        /// Answers.
        #[op]
        async fn ping(&self) -> bool;
    }
}

/// The implementations, whose clients have a visibility each.
mod services {
    use upwell_test_macros::test_handlers;
    use upwell_test_utils::protocol::spec::TestTransport;

    use super::specs;

    /// A type with the name that a client's transport often has.
    pub struct C(pub u32);

    /// The address of the orders.
    pub const ORDERS: &str = "orders";

    /// The users.
    pub struct Users;

    #[test_handlers(id = "users", client = pub UserClient)]
    impl specs::Crud<&'static str> for Users {
        async fn create(&self, item: &'static str) -> String {
            format!("user {item}")
        }
    }

    /// The orders.
    pub struct Orders;

    #[test_handlers(client = pub(crate) OrderClient, id = self::ORDERS)]
    impl specs::Crud<C> for Orders {
        async fn create(&self, item: C) -> String {
            format!("order {}", item.0)
        }
    }

    /// A type that implements a spec at the spec's own address.
    pub struct Health;

    #[test_handlers(client = HealthClient)]
    impl specs::HealthApi for Health {
        async fn check(&self) -> String {
            "own".to_owned()
        }
    }

    /// Asks [`Health`] through its client, which is private to this module.
    pub async fn check_health(transport: TestTransport) -> Option<String> {
        HealthClient::new(transport).check(()).await.ok()
    }
}

use services::{C, Health, OrderClient, Orders, UserClient, Users};

/// An address with the name that generated code gives to a constant of its own.
const ADDRESS: &str = "constant/health";

/// A type whose address is that of [`ADDRESS`].
struct Constant;

#[test_handlers(id = ADDRESS, client = ConstantClient)]
impl specs::HealthApi for Constant {
    async fn check(&self) -> String {
        "constant".to_owned()
    }
}

/// An implementation of a deprecated spec, which only the block mentions.
struct Ping;

#[test_handlers(client = PingClient)]
#[allow(deprecated)]
impl specs::PingApi for Ping {
    async fn ping(&self) -> bool {
        true
    }
}

/// Implements the health of `$subject` with the client `$client`, fragments of this macro.
macro_rules! health_with {
    ($subject:ident, $id:expr, $vis:vis $client:ident) => {
        /// A type whose client is named through fragments.
        struct $subject;

        #[test_handlers(id = $id, client = $vis $client)]
        impl specs::HealthApi for $subject {
            async fn check(&self) -> String {
                stringify!($subject).to_owned()
            }
        }
    };
}

health_with!(Plain, "plain/health", PlainClient);
health_with!(Visible, "visible/health", pub(crate) VisibleClient);

#[tokio::test]
async fn the_clients_of_two_uses_of_a_generic_spec_reach_their_implementations() {
    with_session("spec-client-alias", async |session| {
        let server = TestSpecServer::new(session)
            .serve(Arc::new(Users))
            .serve(Arc::new(Orders));
        let users = UserClient::new(server.transport());
        let orders = OrderClient::new(server.transport());
        let created = users.create(("ada",)).await;
        let ordered = orders.create((C(7),)).await;

        assert_eq!(created.ok().as_deref(), Some("user ada"));
        assert_eq!(ordered.ok().as_deref(), Some("order 7"));
    })
    .await;
}

#[tokio::test]
async fn a_client_without_an_address_reaches_the_specs_own() {
    with_session("spec-client-alias-own", async |session| {
        let transport = TestTransport::serving(Arc::new(Health), session);
        let checked = services::check_health(transport).await;

        assert_eq!(checked.as_deref(), Some("own"));
    })
    .await;
}

#[tokio::test]
async fn a_client_reaches_an_address_in_a_constant_and_borrows_its_transport() {
    with_session("spec-client-alias-constant", async |session| {
        let transport = TestTransport::serving(Arc::new(Constant), session);
        let client = ConstantClient::<TestTransport, &TestTransport>::over(&transport);
        let checked = client.check(()).await;

        assert_eq!(checked.ok().as_deref(), Some("constant"));
    })
    .await;
}

#[tokio::test]
async fn a_client_of_a_deprecated_spec_reaches_its_implementation() {
    with_session("spec-client-alias-deprecated", async |session| {
        let client = PingClient::new(TestTransport::serving(Arc::new(Ping), session));

        assert_eq!(client.ping(()).await.ok(), Some(true));
    })
    .await;
}

#[tokio::test]
async fn a_client_is_named_by_the_fragments_of_a_declarative_macro() {
    with_session("spec-client-alias-fragment", async |session| {
        let server = TestSpecServer::new(session)
            .serve(Arc::new(Plain))
            .serve(Arc::new(Visible));
        let plain = PlainClient::new(server.transport()).check(()).await;
        let visible = VisibleClient::new(server.transport()).check(()).await;

        assert_eq!(plain.ok().as_deref(), Some("Plain"));
        assert_eq!(visible.ok().as_deref(), Some("Visible"));
    })
    .await;
}
