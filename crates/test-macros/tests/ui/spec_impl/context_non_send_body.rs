use std::rc::Rc;
use std::sync::Arc;

use upwell::component;
use upwell_test_macros::{test_handlers, test_spec};

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// A component.
#[component]
struct Audit;

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u32, #[context] audit: Arc<Audit>) -> u32 {
        let shared = Rc::new(amount);

        std::future::ready(audit).await;

        *shared
    }
}

fn main() {}
