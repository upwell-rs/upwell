use upwell_test_macros::test_spec;

/// A spec with a parameter of an anonymous type.
#[test_spec]
trait LedgerApi {
    async fn put(&self, value: impl Into<String>);
}

fn main() {}
