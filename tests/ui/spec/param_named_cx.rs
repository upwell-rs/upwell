use upwell_test_macros::test_spec;

/// A spec with a parameter named like the call context.
#[test_spec]
trait LedgerApi {
    async fn add(&self, cx: u8) -> u8;
}

/// A spec with a parameter named like the call context, as a raw identifier.
#[test_spec]
trait StoreApi {
    async fn put(&self, r#cx: u8) -> u8;
}

fn main() {}
