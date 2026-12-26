use upwell_test_macros::test_spec;

/// A spec with an operation named like the client's constructor.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn new(&self);
}

fn main() {}
