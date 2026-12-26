//! Implementations of one spec that are told apart by their addresses, on one server, and the clients
//! that call each of them.

#![cfg(all(feature = "server", feature = "client"))]

use std::sync::Arc;

use upwell::spec::{SpecClient as _, SpecDescriptor, SpecInstance};
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestSpecServer, TestTransport, with_session};

/// The spec under test, in a module so that the implementations name it by path.
mod specs {
    use upwell_test_macros::test_spec;

    /// The shape of an API that stores values.
    #[test_spec]
    pub trait Crud<T: Send + 'static> {
        /// Stores a value and says where.
        #[tagged]
        async fn create(&self, item: T) -> String;
    }
}

use specs::{Crud, CrudClient, CrudClientAt, crud};

/// A user.
pub struct User(pub &'static str);

/// An order.
pub struct Order(pub u32);

/// A spec that extends a use of the generic one.
#[test_spec(extends(Crud<User>))]
pub trait AdminApi: Crud<User> {
    /// The number of users.
    #[op]
    async fn count(&self) -> usize;
}

/// The health of a part of the program.
#[test_spec]
pub trait HealthApi {
    /// The part that answers.
    #[op]
    async fn check(&self) -> String;
}

/// The address of the orders, which their server and their clients share.
pub const ORDERS: &str = "orders";

/// The users.
struct Users;

#[test_handlers(id = "users")]
impl Crud<User> for Users {
    async fn create(&self, item: User) -> String {
        format!("user {}", item.0)
    }
}

#[test_handlers(id = "admin")]
impl AdminApi for Users {
    async fn count(&self) -> usize {
        2
    }
}

#[test_handlers(id = "users/health")]
impl HealthApi for Users {
    async fn check(&self) -> String {
        "users".to_owned()
    }
}

/// The orders.
struct Orders;

#[test_handlers(id = self::ORDERS)]
impl Crud<Order> for Orders {
    async fn create(&self, item: Order) -> String {
        format!("order {}", item.0)
    }
}

#[test_handlers(id = "orders/health")]
impl HealthApi for Orders {
    async fn check(&self) -> String {
        "orders".to_owned()
    }
}

/// One type that stores both, at an address each.
struct Store;

#[test_handlers(id = "store/users")]
impl Crud<User> for Store {
    async fn create(&self, item: User) -> String {
        format!("stored user {}", item.0)
    }
}

#[test_handlers(id = "store/orders")]
impl Crud<Order> for Store {
    async fn create(&self, item: Order) -> String {
        format!("stored order {}", item.0)
    }
}

/// Defines an instance of a spec by hand, as a crate does that cannot see the implementation.
macro_rules! instance {
    ($(#[$doc:meta])* $name:ident, $spec:expr, $address:expr) => {
        $(#[$doc])*
        struct $name;

        impl SpecInstance for $name {
            const SPEC: &'static SpecDescriptor = &$spec;
            const ADDRESS: &'static str = $address;
        }
    };
}

instance!(
    /// The users of [`Users`].
    UsersInstance,
    crud::SPEC,
    "users"
);
instance!(
    /// The administration of [`Users`].
    AdminInstance,
    admin_api::SPEC,
    "admin"
);
instance!(
    /// The orders of [`Orders`].
    OrdersInstance,
    crud::SPEC,
    ORDERS
);
instance!(
    /// The users of [`Store`].
    StoredUsers,
    crud::SPEC,
    "store/users"
);
instance!(
    /// The orders of [`Store`].
    StoredOrders,
    crud::SPEC,
    "store/orders"
);

#[tokio::test]
async fn one_server_answers_a_client_of_each_use_of_a_generic_spec() {
    with_session("spec-instances", async |session| {
        let server = TestSpecServer::new(session)
            .serve(Arc::new(Users))
            .serve(Arc::new(Orders));
        let users = CrudClientAt::<User, UsersInstance, _>::new(server.transport());
        let orders = CrudClientAt::<Order, OrdersInstance, _>::new(server.transport());
        let created = users.create((User("ada"),)).await;
        let ordered = orders.create((Order(7),)).await;

        assert_eq!(created.ok().as_deref(), Some("user ada"));
        assert_eq!(ordered.ok().as_deref(), Some("order 7"));
    })
    .await;
}

#[tokio::test]
async fn one_type_answers_for_two_arguments_of_a_generic_spec() {
    with_session("spec-instances-store", async |session| {
        let transport = TestTransport::serving(Arc::new(Store), session);
        let users = CrudClientAt::<User, StoredUsers, TestTransport, _>::over(&transport);
        let orders = CrudClientAt::<Order, StoredOrders, TestTransport, _>::over(&transport);
        let created = users.create((User("ada"),)).await;
        let ordered = orders.create((Order(7),)).await;

        assert_eq!(created.ok().as_deref(), Some("stored user ada"));
        assert_eq!(ordered.ok().as_deref(), Some("stored order 7"));
    })
    .await;
}

#[tokio::test]
async fn an_extended_implementation_at_another_address_is_called_over_the_same_transport() {
    with_session("spec-instances-extended", async |session| {
        let transport = TestTransport::serving(Arc::new(Users), session);
        let admin = AdminApiClientAt::<AdminInstance, _>::new(transport);
        let users = CrudClientAt::<User, UsersInstance, TestTransport, _>::over(admin.transport());
        let counted = admin.count(()).await;
        let created = users.create((User("ada"),)).await;

        assert_eq!(counted.ok(), Some(2));
        assert_eq!(created.ok().as_deref(), Some("user ada"));
        assert!(admin.crud().create((User("ada"),)).await.is_err());
    })
    .await;
}

#[tokio::test]
async fn the_client_of_the_specs_own_address_does_not_reach_another_one() {
    with_session("spec-instances-own", async |session| {
        let client = CrudClient::<User, _>::new(TestTransport::serving(Arc::new(Users), session));

        assert!(client.create((User("ada"),)).await.is_err());
    })
    .await;
}

#[tokio::test]
async fn an_extra_method_calls_under_the_address_of_the_instance() {
    let client = CrudClientAt::<User, UsersInstance, _>::new(TestTransport::new());

    client.transport().reply("stored".to_owned());

    let created = client.create_with_tag((User("ada"),), "fresh").await;
    let (path, _) = client.transport().take_sent().expect("the call was sent");

    assert_eq!(created.ok().as_deref(), Some("stored"));
    assert_eq!(path, "users.create#fresh");
}
