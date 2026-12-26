use std::sync::Arc;

use upwell_test_macros::{test_handlers, test_spec};

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// A type that is no component.
struct Audit;

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u32, #[context] audit: Arc<Audit>) -> u32 {
        let _ = audit;

        amount
    }
}

fn main() {}
