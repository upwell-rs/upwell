use upwell_test_macros::test_spec;

#[test_spec]
trait LedgerApi {
    async fn add(&mut self, amount: u8) -> u8;
}

#[test_spec]
trait FactoryApi {
    async fn create(name: String) -> u8;
}

fn main() {}
