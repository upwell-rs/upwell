use upwell_test_macros::test_spec;

/// A spec with a destructured parameter.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn add(&self, (a, b): (u8, u8)) -> u8;
}

fn main() {}
