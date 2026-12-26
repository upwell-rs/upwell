//! The methods of a spec without a marker, through the test protocol's macros: each is a plain
//! trait method, whatever its form, and none is an operation.

use std::fmt::Display;
use std::rc::Rc;

use upwell::spec::OpDescriptor;
use upwell_test_macros::{test_handlers, test_spec};
use upwell_test_utils::protocol::spec::{TestOpRoute, TestTransport};

/// A spec with one operation beside methods of every other form.
#[test_spec]
trait LedgerApi {
    /// Records an amount and returns the new balance.
    #[op]
    async fn record(&self, amount: u32) -> u32;

    fn balance(&self) -> u32;

    async fn audit(&self, note: Rc<str>) -> Rc<str>;

    fn describe<T: Display>(&self, owner: T, note: impl Into<String>) -> String;

    fn merged(&self, other: &Self) -> Self
    where
        Self: Sized;

    fn deposit(&mut self, amount: (u32, u32));

    async fn drain(&mut self) -> u32;

    fn opened(balance: u32) -> Self
    where
        Self: Sized;

    fn is_empty(&self) -> bool {
        self.balance() == 0
    }
}

/// A ledger that implements every method.
struct Ledger {
    balance: u32,
}

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u32) -> u32 {
        self.balance + amount
    }

    fn balance(&self) -> u32 {
        self.balance
    }

    async fn audit(&self, note: Rc<str>) -> Rc<str> {
        let kept = Rc::clone(&note);

        tokio::task::yield_now().await;

        kept
    }

    fn describe<T: Display>(&self, owner: T, note: impl Into<String>) -> String {
        format!("{owner}: {}, {}", self.balance, note.into())
    }

    fn merged(&self, other: &Self) -> Self {
        Self::opened(self.balance + other.balance)
    }

    fn deposit(&mut self, (whole, factor): (u32, u32)) {
        self.balance += whole * factor;
    }

    async fn drain(&mut self) -> u32 {
        std::mem::take(&mut self.balance)
    }

    fn opened(balance: u32) -> Self {
        Self { balance }
    }
}

/// The names of `ops`.
fn names(ops: &[OpDescriptor]) -> Vec<&'static str> {
    ops.iter().map(|op| op.name).collect()
}

#[test]
fn a_method_of_any_sync_form_is_called_as_it_was_written() {
    let mut ledger = Ledger::opened(2);

    ledger.deposit((3, 4));

    assert_eq!(ledger.balance(), 14);
    assert_eq!(ledger.describe(7u8, "rent"), "7: 14, rent");
    assert_eq!(ledger.merged(&Ledger::opened(6)).balance(), 20);
    assert!(!ledger.is_empty());
}

#[tokio::test]
async fn an_unmarked_async_fn_is_not_lowered_to_a_send_future() {
    let mut ledger = Ledger::opened(5);

    assert_eq!(&*ledger.audit("rent".into()).await, "rent");
    assert_eq!(ledger.drain().await, 5);
    assert!(ledger.is_empty());
}

#[test]
fn only_the_marked_method_is_an_operation() {
    let routes: Vec<_> = <Ledger as LedgerApi>::__UPWELL_ROUTES
        .iter()
        .map(TestOpRoute::name)
        .collect();

    assert_eq!(names(ledger_api::SPEC.ops), ["record"]);
    assert_eq!(routes, ["record"]);
}

/// A method of the client's own would be called instead of the one of this trait with its name.
trait ClientWithout {
    /// Says that the client has no method `balance`.
    fn balance(&self) -> bool {
        true
    }
}

impl<C> ClientWithout for LedgerApiClient<C> {}

#[test]
fn the_client_has_no_method_for_an_unmarked_one() {
    let client = LedgerApiClient::new(TestTransport::new());

    assert!(client.balance());
}
