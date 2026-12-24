use upwell_test_macros::test_spec;

/// A spec whose two operations have one marker name.
#[test_spec]
trait LedgerApi {
    async fn record_tx(&self);
    async fn record__tx(&self);
}

fn main() {}
