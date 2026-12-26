use upwell_test_macros::test_handlers;

mod specs {
    use upwell_test_macros::test_spec;

    /// A spec of a crate whose `server` feature is off.
    #[test_spec]
    pub trait LedgerApi {
        #[op]
        async fn record(&self, amount: u32) -> u32;
    }
}

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl specs::LedgerApi for Ledger {
    async fn record(&self, amount: u32) -> u32 {
        amount
    }
}

fn main() {}
