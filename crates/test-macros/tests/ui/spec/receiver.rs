use upwell_test_macros::test_spec;

/// A spec with a `&mut self` operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn add(&mut self, amount: u8) -> u8;
}

/// A spec with an operation that has no receiver.
#[test_spec]
trait FactoryApi {
    #[op]
    async fn create(name: String) -> u8;
}

fn main() {}
