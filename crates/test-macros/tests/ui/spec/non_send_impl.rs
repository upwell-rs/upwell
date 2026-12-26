use std::rc::Rc;

use upwell_test_macros::test_spec;

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// An implementation that holds a value that is not `Send` across an await.
struct Ledger;

impl LedgerApi for Ledger {
    async fn record(&self, amount: u32) -> u32 {
        let shared = Rc::new(amount);

        std::future::ready(()).await;

        *shared
    }
}

fn main() {}
