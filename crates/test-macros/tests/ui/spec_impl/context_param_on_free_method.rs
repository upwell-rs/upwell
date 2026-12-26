use std::sync::Arc;

use upwell::component;
use upwell_test_macros::{test_handlers, test_spec};

/// A spec with an operation and a method that is none.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;

    async fn total(&self) -> u32;
}

/// A component.
#[component]
struct Audit;

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u32, #[context] _audit: Arc<Audit>) -> u32 {
        amount
    }

    async fn total(&self, #[context] _audit: Arc<Audit>) -> u32 {
        0
    }
}

fn main() {}
