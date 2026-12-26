//! The lowered form of a spec trait, through the test protocol's `#[test_spec]`: which methods
//! are operations, how the hidden items are reached, and what an implementation may override.

use std::convert::Infallible;

use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::TestHead;
use upwell_test_utils::protocol::spec::{TestOpRoute, TestSpecCall, with_call};

/// The specs under test, in a module so that they are reached by path.
mod specs {
    use upwell_test_macros::test_spec;

    /// The error of a ledger.
    #[derive(Debug, PartialEq, Eq)]
    pub struct LedgerFull;

    /// A spec with a required, a provided, a dispatched and a compiled-out operation, and a method
    /// that is no operation.
    #[test_spec(id = "ledger")]
    pub trait LedgerApi {
        /// Records an amount and returns the new balance.
        #[op]
        async fn record(&self, amount: u32, note: String) -> Result<u32, LedgerFull>;

        #[op]
        async fn describe(&self) -> String {
            format!("{} of {}", self.name(), self.limit())
        }

        /// Closes the ledger with a note, and returns the note.
        #[audited]
        async fn close(&self, note: String) -> Result<String, LedgerFull> {
            tokio::task::yield_now().await;

            Ok(format!("{}: {note}", self.name()))
        }

        #[cfg(any())]
        #[op]
        async fn never(&self, missing: Missing);

        fn limit(&self) -> u32;

        fn name(&self) -> &'static str {
            "ledger"
        }
    }
}

/// A module that re-exports the spec under another name.
mod exported {
    pub use super::specs::LedgerApi as Accounts;
}

use specs::LedgerApi as Renamed;
use specs::LedgerFull;

/// A ledger that implements the spec by hand, with only the methods the trait requires.
struct Ledger {
    limit: u32,
}

impl Renamed for Ledger {
    async fn record(&self, amount: u32, note: String) -> Result<u32, LedgerFull> {
        tokio::task::yield_now().await;

        if amount > self.limit || note.is_empty() {
            return Err(LedgerFull);
        }

        Ok(amount)
    }

    fn limit(&self) -> u32 {
        self.limit
    }
}

/// A spec with an operation that `AdminApi` declares too.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> &'static str;
}

/// A spec that extends another.
#[test_spec(extends(HealthApi))]
trait AdminApi: HealthApi {
    #[op]
    async fn check(&self) -> &'static str;
}

/// An implementation of both specs that answers from the call context.
struct Admin;

impl HealthApi for Admin {
    async fn check(&self) -> &'static str {
        "health"
    }
}

impl AdminApi for Admin {
    async fn check(&self) -> &'static str {
        "admin"
    }

    async fn __upwell_call_check(&self, cx: &mut TestSpecCall) -> &'static str {
        match cx.scope().extract::<TestHead>().await {
            Ok(_) => "admin in a call",
            Err(_) => "admin without a head",
        }
    }
}

fn names<T>(routes: &[TestOpRoute<T>]) -> Vec<&'static str> {
    routes.iter().map(TestOpRoute::name).collect()
}

fn assert_send<T: Send>(value: T) -> T {
    value
}

#[test]
fn the_hidden_items_follow_a_renamed_and_a_re_exported_trait() {
    assert_eq!(<Ledger as Renamed>::__UPWELL_SPEC.id, "ledger");
    assert_eq!(<Ledger as exported::Accounts>::__UPWELL_SPEC.id, "ledger");
    assert_eq!(
        names(<Ledger as exported::Accounts>::__UPWELL_ROUTES),
        ["record", "describe", "close"]
    );
}

#[tokio::test]
async fn required_and_provided_operations_are_called_through_their_routes() {
    with_call("spec-lowering", async |mut cx| {
        let ledger = Ledger { limit: 5 };
        let [record, describe, _] = <Ledger as Renamed>::__UPWELL_ROUTES else {
            panic!("the spec has three operations");
        };
        let recorded = record
            .call(&ledger, &mut cx, (3u32, "rent".to_owned()))
            .await;
        let refused = record
            .call(&ledger, &mut cx, (6u32, "rent".to_owned()))
            .await;
        let described = describe.call(&ledger, &mut cx, ()).await;

        assert_eq!(recorded, Ok(Ok::<u32, LedgerFull>(3)));
        assert_eq!(refused, Ok(Err::<u32, LedgerFull>(LedgerFull)));
        assert_eq!(
            described,
            Ok(Ok::<String, Infallible>("ledger of 5".to_owned()))
        );
    })
    .await;
}

#[tokio::test]
async fn a_dispatched_operation_runs_the_protocols_dispatch() {
    with_call("spec-lowering", async |mut cx| {
        let ledger = Ledger { limit: 5 };
        let [_, _, close] = <Ledger as Renamed>::__UPWELL_ROUTES else {
            panic!("the spec has three operations");
        };
        let closed = assert_send(close.call(&ledger, &mut cx, ("done".to_owned(),))).await;

        assert_eq!(
            closed,
            Ok(Ok::<String, LedgerFull>("ledger: done".to_owned()))
        );
        assert_eq!(cx.audited(), [r#"close("done",)"#]);
    })
    .await;
}

#[tokio::test]
async fn an_operation_is_called_directly_as_a_send_future() {
    async fn check<T: Renamed>(spec: &T) -> (Result<u32, LedgerFull>, String) {
        let recorded = assert_send(spec.record(3, "rent".to_owned())).await;
        let described = assert_send(spec.describe()).await;

        (recorded, described)
    }

    let (recorded, described) = check(&Ledger { limit: 5 }).await;

    assert_eq!(recorded, Ok(3));
    assert_eq!(described, "ledger of 5");
}

#[tokio::test]
async fn a_bridge_with_dispatch_is_a_send_future_of_any_implementation() {
    async fn check<T: Renamed>(spec: &T, cx: &mut TestSpecCall) -> Result<String, LedgerFull> {
        assert_send(spec.__upwell_call_close(cx, "done".to_owned())).await
    }

    with_call("spec-lowering", async |mut cx| {
        let closed = check(&Ledger { limit: 5 }, &mut cx).await;

        assert_eq!(closed, Ok("ledger: done".to_owned()));
    })
    .await;
}

#[test]
fn an_extending_spec_reaches_the_descriptor_it_extends() {
    let [extended] = <Admin as AdminApi>::__UPWELL_SPEC.extends else {
        panic!("the spec extends one spec");
    };

    assert_eq!(<Admin as AdminApi>::__UPWELL_SPEC.id, "admin_api");
    assert_eq!(extended.id, "health_api");
}

#[tokio::test]
async fn specs_with_an_operation_of_one_name_keep_their_own_bridges() {
    with_call("spec-lowering", async |mut cx| {
        let [health] = <Admin as HealthApi>::__UPWELL_ROUTES else {
            panic!("the spec has one operation");
        };
        let [admin] = <Admin as AdminApi>::__UPWELL_ROUTES else {
            panic!("the spec has one operation");
        };
        let from_health = health.call(&Admin, &mut cx, ()).await;
        let from_admin = admin.call(&Admin, &mut cx, ()).await;

        assert_eq!(from_health, Ok(Ok::<&'static str, Infallible>("health")));
        assert_eq!(
            from_admin,
            Ok(Ok::<&'static str, Infallible>("admin in a call"))
        );
        assert_eq!(<Admin as AdminApi>::check(&Admin).await, "admin");
    })
    .await;
}
