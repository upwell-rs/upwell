//! The bounds on the parameters of a generic spec: those an operation needs count wherever they come
//! from, and a parameter that no operation carries needs none.

#![cfg(all(feature = "server", feature = "client"))]

use std::rc::Rc;
use std::sync::Arc;

use upwell::spec::SpecClient as _;
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestTransport, with_session};

/// What a message is.
trait Message: Send + 'static {}

impl Message for u8 {}

/// A value that has a key.
trait Keyed {
    /// The key, which can travel whether or not the value can.
    type Key: Send + 'static;
}

impl Keyed for Rc<str> {
    type Key = String;
}

/// A type that is `Send` whatever its parameter is.
#[derive(Debug, PartialEq, Eq)]
struct Named<T>(&'static str, std::marker::PhantomData<fn() -> T>);

/// The bounds of `T` come through another trait, and those of `K` from the `where` clause.
#[test_spec]
trait SendApi<T: Message, K>
where
    K: Clone + Send + 'static,
{
    /// Sends a message under a key.
    #[op]
    async fn send(&self, message: T, key: K) -> Vec<K>;
}

/// No operation carries `Note`, which has no bound, not even a size.
#[test_spec]
trait NoteApi<T: Send + 'static, Note: ?Sized> {
    /// Stores a value.
    #[op]
    async fn store(&self, value: T) -> T;

    /// The length of a note, which is no operation.
    fn length(&self, note: &Note) -> usize;
}

/// Only the key of `T` is carried.
#[test_spec]
trait KeyApi<T: Keyed> {
    /// The key of the value.
    #[op]
    async fn key(&self) -> T::Key;
}

/// What is carried around `T` is `Send` without a bound on it.
#[test_spec]
trait NameApi<T: 'static> {
    /// The name of the type.
    #[op]
    async fn name(&self) -> Named<T>;
}

/// The implementation of every spec.
struct Office;

#[test_handlers]
impl SendApi<u8, char> for Office {
    async fn send(&self, message: u8, key: char) -> Vec<char> {
        vec![key; usize::from(message)]
    }
}

#[test_handlers]
impl NoteApi<u8, str> for Office {
    async fn store(&self, value: u8) -> u8 {
        value
    }

    fn length(&self, note: &str) -> usize {
        note.len()
    }
}

#[test_handlers]
impl KeyApi<Rc<str>> for Office {
    async fn key(&self) -> String {
        "desk".to_owned()
    }
}

#[test_handlers]
impl NameApi<Rc<str>> for Office {
    async fn name(&self) -> Named<Rc<str>> {
        Named("str", std::marker::PhantomData)
    }
}

#[tokio::test]
async fn a_bound_counts_wherever_it_comes_from() {
    with_session("spec-generic-bounds-implied", async |session| {
        let client =
            SendApiClient::<u8, char, _>::new(TestTransport::serving(Arc::new(Office), session));

        assert_eq!(client.send((2, 'a')).await.ok(), Some(vec!['a', 'a']));
    })
    .await;
}

#[tokio::test]
async fn a_parameter_that_no_operation_carries_needs_no_bound() {
    with_session("spec-generic-bounds-unused", async |session| {
        let transport = TestTransport::serving(Arc::new(Office), session);
        let client = NoteApiClient::<u8, str, TestTransport, _>::over(&transport);

        assert_eq!(client.store((3,)).await.ok(), Some(3));
        assert_eq!(Office.length("note"), 4);
    })
    .await;
}

#[tokio::test]
async fn only_what_is_carried_has_to_travel() {
    with_session("spec-generic-bounds-around", async |session| {
        let transport = TestTransport::serving(Arc::new(Office), session);
        let keys = KeyApiClient::<Rc<str>, TestTransport, _>::over(&transport);
        let names = NameApiClient::<Rc<str>, TestTransport, _>::over(&transport);

        assert_eq!(keys.key(()).await.ok(), Some("desk".to_owned()));
        assert_eq!(
            names.name(()).await.ok(),
            Some(Named("str", std::marker::PhantomData))
        );
    })
    .await;
}
