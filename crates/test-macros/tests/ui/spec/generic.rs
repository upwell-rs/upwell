use upwell_test_macros::test_spec;

/// A spec with a generic operation.
#[test_spec]
trait StoreApi {
    #[op]
    async fn put<T>(&self, value: T) -> u8;
}

fn main() {}
