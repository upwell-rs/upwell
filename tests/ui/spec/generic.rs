use upwell_test_macros::test_spec;

#[test_spec]
trait LedgerApi<T> {
    async fn add(&self, amount: u8) -> u8;
}

#[test_spec]
trait StoreApi {
    async fn put<T>(&self, value: T) -> u8;
}

fn main() {}
