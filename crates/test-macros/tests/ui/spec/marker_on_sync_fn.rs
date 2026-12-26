use upwell_test_macros::test_spec;

/// A spec whose markers stand on methods that are not `async`.
#[test_spec]
trait LedgerApi {
    #[op]
    fn limit(&self) -> u32;

    #[audited]
    fn close(&self) {}
}

fn main() {}
