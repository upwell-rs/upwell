use std::rc::Rc;

use upwell_test_macros::test_spec;

#[test_spec]
trait LedgerApi {
    async fn record(&self, amount: u32) -> u32;
}

struct Ledger;

impl LedgerApi for Ledger {
    async fn record(&self, amount: u32) -> u32 {
        let shared = Rc::new(amount);

        std::future::ready(()).await;

        *shared
    }
}

fn main() {}
