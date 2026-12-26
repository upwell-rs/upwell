use upwell_test_macros::test_spec;

/// A spec with an operation that has a `where` clause.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn duplicate(&self) -> u8
    where
        Self: Clone;
}

fn main() {}
