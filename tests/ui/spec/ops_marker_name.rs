use upwell_test_macros::test_spec;

/// A spec with an operation whose marker would be `Self`.
#[test_spec]
trait LedgerApi {
    async fn self_(&self);
}

fn main() {}
