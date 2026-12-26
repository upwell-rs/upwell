use upwell_test_macros::test_spec;

/// A spec with two operations that are not valid, around one that is.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&mut self, amount: u32);

    #[op]
    async fn balance(&self) -> u32;

    #[op]
    async fn find<T>(&self, key: T);
}

fn main() {}
