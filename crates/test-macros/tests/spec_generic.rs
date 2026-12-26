//! Generic specs, through the test protocol's `#[test_spec]`: one trait implemented for several
//! arguments, the clients and markers of each, and a spec that extends a generic one.

#![cfg(all(feature = "server", feature = "client"))]

use std::convert::Infallible;
use std::rc::Rc;
use std::sync::Arc;

use upwell::spec::{CallableWith, Operation, SpecClient as _};
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::TestHead;
use upwell_test_utils::protocol::spec::{TestTransport, with_session};

/// The specs under test, in a module so that the implementations name them by path.
mod specs {
    use upwell_test_macros::test_spec;

    /// The key under which a value is stored.
    #[derive(Debug, PartialEq, Eq)]
    pub struct Id(pub usize);

    /// A value that has a label.
    pub trait Labelled {
        /// What the label is made of.
        type Label: Send + 'static;

        /// The label.
        fn label(&self) -> Self::Label;
    }

    /// The shape of an API that stores values.
    #[test_spec]
    pub trait Crud<T: Send + 'static> {
        /// Stores a value.
        #[op]
        async fn create(&self, item: T) -> Id;

        /// Reads a value back.
        #[tagged]
        async fn read(&self, id: Id) -> Result<T, Id>;

        /// Whether a value can be deleted.
        #[op]
        async fn deletable(&self, item: T) -> bool {
            drop(item);

            false
        }

        /// The name of the store, which is no operation.
        fn store(&self) -> &'static str;
    }

    /// Labels a value. A bound of the trait names `Self`, which only the trait has.
    #[test_spec]
    pub trait LabelApi<T: Labelled, Prefix>
    where
        Self: AsRef<str>,
        Prefix: std::fmt::Debug + Send + 'static,
    {
        /// The label of a value.
        #[audited]
        async fn label(&self, prefix: Prefix) -> T::Label;
    }
}

use specs::{Crud, CrudClient, Id, LabelApi, LabelApiClient, Labelled, crud, label_api};

/// A user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User(pub &'static str);

/// An order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order(pub u32);

impl Labelled for User {
    type Label = String;

    fn label(&self) -> String {
        self.0.to_owned()
    }
}

/// Pages of a fixed size.
#[test_spec]
pub trait PageApi<T, const N: usize>
where
    T: Clone + Send + 'static,
{
    /// A full page.
    #[op]
    async fn page(&self, first: T) -> [T; N];
}

/// A spec that extends one use of a generic spec.
#[test_spec(extends(Crud<User>))]
pub trait AdminApi: Crud<User> {
    /// The number of users.
    #[op]
    async fn count(&self) -> usize;
}

/// A generic spec that extends another with its own parameter.
#[test_spec(extends(specs::Crud<T>))]
pub trait ArchiveApi<T: Clone + Send + 'static>: specs::Crud<T> {
    /// Archives a value.
    #[op]
    async fn archive(&self, item: T) -> bool;
}

/// A spec that extends a generic spec for a type with a lifetime of its own, which has the usual
/// name of a transport's lifetime.
#[test_spec(extends(Crud<for<'t> fn(&'t u8)>))]
pub trait CallbackApi: Crud<for<'t> fn(&'t u8)> {}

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

/// The users.
struct Users;

#[test_handlers]
impl Crud<User> for Users {
    async fn create(&self, item: User) -> Id {
        Id(item.0.len())
    }

    async fn read(&self, id: Id) -> Result<User, Id> {
        if id.0 == 0 { Err(id) } else { Ok(User("ada")) }
    }

    fn store(&self) -> &'static str {
        "users"
    }
}

#[test_handlers]
impl AdminApi for Users {
    async fn count(&self) -> usize {
        self.store().len()
    }
}

impl AsRef<str> for Users {
    fn as_ref(&self) -> &str {
        "users"
    }
}

#[test_handlers]
impl LabelApi<User, u8> for Users {
    async fn label(&self, prefix: u8) -> String {
        format!("{prefix}{}", User("ada").label())
    }
}

#[test_handlers]
impl PageApi<User, 2> for Users {
    async fn page(&self, first: User) -> [User; 2] {
        [first.clone(), first]
    }
}

/// Pages of three.
struct Triples;

/// Pages whose size is written as an expression, which has braces.
#[test_handlers]
impl PageApi<User, { 1 + 2 }> for Triples {
    async fn page(&self, first: User) -> [User; 3] {
        [first.clone(), first.clone(), first]
    }
}

/// The size of the pages of the orders.
const ORDER_PAGE: usize = 2;

/// The orders.
struct Orders;

/// Pages whose size is a constant in braces.
#[test_handlers]
impl PageApi<Order, { ORDER_PAGE }> for Orders {
    async fn page(&self, first: Order) -> [Order; ORDER_PAGE] {
        [first.clone(), first]
    }
}

#[test_handlers]
impl Crud<Order> for Orders {
    async fn create(&self, item: Order, #[context] _head: TestHead) -> Id {
        Id(item.0 as usize + 100)
    }

    async fn read(&self, id: Id) -> Result<Order, Id> {
        Err(id)
    }

    async fn deletable(&self, item: Order) -> bool {
        item.0 > 1
    }

    fn store(&self) -> &'static str {
        "orders"
    }
}

/// Compiles for a transport that can carry a generic operation, whatever its argument.
fn carried<T, Transport>() -> &'static str
where
    T: Send + 'static,
    crud::Create<T>: CallableWith<Transport>,
{
    crud::Create::<T>::NAME
}

/// The input of the operation `O`, given by the caller.
fn input<O: Operation>(input: O::Input) -> O::Input {
    input
}

#[tokio::test]
async fn each_implementation_answers_the_client_with_its_argument() {
    with_session("spec-generic-users", async |session| {
        let users = CrudClient::<User, _>::new(TestTransport::serving(Arc::new(Users), session));

        assert_eq!(users.create((User("grace"),)).await.ok(), Some(Id(5)));
        assert_eq!(users.read((Id(1),)).await.ok(), Some(User("ada")));
        assert_eq!(users.deletable((User("ada"),)).await.ok(), Some(false));
        assert_eq!(Users.store(), "users");
    })
    .await;

    with_session("spec-generic-orders", async |session| {
        let orders = CrudClient::<Order, _>::new(TestTransport::serving(Arc::new(Orders), session));

        assert_eq!(orders.create((Order(7),)).await.ok(), Some(Id(107)));
        assert!(orders.read((Id(1),)).await.is_err());
        assert_eq!(orders.deletable((Order(7),)).await.ok(), Some(true));
        assert_eq!(Orders.store(), "orders");
    })
    .await;
}

#[tokio::test]
async fn bounded_and_const_parameters_reach_the_implementation() {
    with_session("spec-generic-bounds", async |session| {
        let transport = TestTransport::serving(Arc::new(Users), session);
        let labels = LabelApiClient::<User, u8, TestTransport, _>::over(&transport);
        let pages = PageApiClient::<User, 2, TestTransport, _>::over(&transport);

        assert_eq!(labels.label((4,)).await.ok(), Some("4ada".to_owned()));
        assert_eq!(
            pages.page((User("ada"),)).await.ok(),
            Some([User("ada"), User("ada")])
        );
    })
    .await;
}

#[tokio::test]
async fn an_accessor_gives_the_client_with_the_extended_argument() {
    with_session("spec-generic-extended", async |session| {
        let admin = AdminApiClient::new(TestTransport::serving(Arc::new(Users), session));
        let users: CrudClient<User, TestTransport, &TestTransport> = admin.crud();

        assert_eq!(users.create((User("ada"),)).await.ok(), Some(Id(3)));
        assert_eq!(admin.count(()).await.ok(), Some(5));
        assert_eq!(admin_api::SPEC.extends, [&crud::SPEC]);
    })
    .await;
}

#[tokio::test]
async fn an_accessor_of_a_generic_spec_passes_its_parameter_on() {
    let archive = ArchiveApiClient::<Order, _>::new(TestTransport::new());

    archive.transport().reply(Id(3));

    let created = archive.crud().create((Order(1),)).await;

    assert_eq!(created.ok(), Some(Id(3)));
    assert_eq!(
        archive.transport().take_sent_as(),
        Some(("crud.create".to_owned(), (Order(1),)))
    );
}

#[tokio::test]
async fn an_implementation_for_a_braced_argument_answers_the_client() {
    with_session("spec-generic-braced", async |session| {
        let pages = PageApiClient::<User, 3, TestTransport, _>::over(TestTransport::serving(
            Arc::new(Triples),
            session,
        ));

        assert_eq!(
            pages.page((User("ada"),)).await.ok(),
            Some([User("ada"), User("ada"), User("ada")])
        );
    })
    .await;

    with_session("spec-generic-braced-constant", async |session| {
        let pages = PageApiClient::<Order, ORDER_PAGE, TestTransport, _>::over(
            TestTransport::serving(Arc::new(Orders), session),
        );

        assert_eq!(
            pages.page((Order(1),)).await.ok(),
            Some([Order(1), Order(1)])
        );
    })
    .await;
}

#[tokio::test]
async fn an_accessor_for_a_type_with_a_lifetime_borrows_the_transport() {
    let client = CallbackApiClient::new(TestTransport::new());

    client.transport().reply(false);

    let deletable = client.crud().deletable((|_: &u8| {},)).await;

    assert_eq!(deletable.ok(), Some(false));
}

#[tokio::test]
async fn an_extra_method_is_on_the_client_of_a_generic_spec() {
    let client = CrudClient::<Order, _>::new(TestTransport::new());

    client.transport().reply(Order(2));

    let read = client.read_with_tag((Id(2),), "fresh").await;

    assert_eq!(read.ok(), Some(Order(2)));
    assert_eq!(
        client.transport().take_sent_as(),
        Some(("crud.read#fresh".to_owned(), (Id(2),)))
    );
}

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

#[test]
fn a_marker_carries_the_types_of_its_argument() {
    let created = input::<crud::Create<User>>((User("ada"),));
    let labelled: <label_api::Label<User, u8> as Operation>::Output = User("ada").label();
    let page: <page_api::Page<Order, 1> as Operation>::Output = [Order(1)];
    let error: Option<<crud::Create<Order> as Operation>::Error> = None::<Infallible>;

    assert_eq!(created, (User("ada"),));
    assert_eq!(labelled, "ada");
    assert_eq!(page, [Order(1)]);
    assert_eq!(error, None);
    assert_eq!(carried::<Order, TestTransport>(), "create");
}

#[test]
fn every_use_of_a_generic_spec_has_one_descriptor() {
    let specs = [
        <crud::Create<User> as Operation>::SPEC,
        <crud::Read<Order> as Operation>::SPEC,
        <Users as Crud<User>>::__UPWELL_SPEC,
        <Orders as Crud<Order>>::__UPWELL_SPEC,
    ];

    for spec in specs {
        assert_eq!(spec.id, "crud");
        assert_eq!(spec.ops, crud::SPEC.ops);
    }
}

#[test]
fn a_marker_and_a_client_ask_nothing_of_their_arguments() {
    let marker = crud::Create::<Rc<str>>::default();
    let copy = marker;
    let client = CrudClient::<Rc<str>, u8>::new(4);

    assert_eq!(format!("{marker:?} {copy:?}"), "Create Create");
    assert_eq!(client.clone().transport(), &4);
}
