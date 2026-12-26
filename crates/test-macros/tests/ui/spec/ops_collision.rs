use upwell_test_macros::test_spec;

/// A spec whose two operations have one marker name.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record_tx(&self);
    #[op]
    async fn record__tx(&self);
}

fn main() {}
