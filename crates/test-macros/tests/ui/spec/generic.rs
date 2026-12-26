use upwell_test_macros::test_spec;

/// A generic spec trait.
#[test_spec]
trait LedgerApi<T> {
    #[op]
    async fn add(&self, amount: u8) -> u8;
}

/// A spec with a generic operation.
#[test_spec]
trait StoreApi {
    #[op]
    async fn put<T>(&self, value: T) -> u8;
}

fn main() {}
