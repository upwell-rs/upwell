use upwell_test_macros::test_spec;

/// A spec in a crate that declares neither `server` nor `client`.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

fn main() {}
