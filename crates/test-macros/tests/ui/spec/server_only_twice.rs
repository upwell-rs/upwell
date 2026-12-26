use upwell_test_macros::test_spec;

/// A spec that marks an operation `server_only` twice.
#[test_spec]
trait LedgerApi {
    #[server_only]
    #[server_only]
    async fn record(&self);
}

fn main() {}
