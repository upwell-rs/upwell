use upwell_test_macros::{test_handlers, test_spec};

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(&self, amount: u32, #[context(late)] peer: upwell_test_utils::protocol::TestPeer) -> u32 {
        let _ = peer;

        amount
    }
}

fn main() {}
