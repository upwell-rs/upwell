use upwell_test_macros::test_spec;

#[test_spec]
trait LedgerApi {
    async fn add(&self, cx: u8) -> u8;
}

fn main() {}
