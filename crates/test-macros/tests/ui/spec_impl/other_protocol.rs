use upwell_test_macros::test_handlers;

mod specs {
    use upwell_test_macros::test_spec;

    /// A spec of another protocol, which registers what this one does.
    #[test_spec(protocol = "other")]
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
