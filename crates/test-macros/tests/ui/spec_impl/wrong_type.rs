use upwell_test_macros::{test_handlers, test_spec};

/// A spec with a required and a provided operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;

    #[op]
    async fn describe(&self) -> String {
        String::new()
    }
}

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u64) -> u32 {
        amount as u32
    }
}

fn main() {}
