use upwell_test_macros::test_spec;

/// A spec with an operation that returns the implementation.
#[test_spec]
trait Merger {
    #[op]
    async fn merge(&self, other: u8) -> Self;
}

/// A spec with an operation that uses an associated type of the trait.
#[test_spec]
trait Lister {
    type Item: Send + 'static;

    #[op]
    async fn list(&self) -> Self::Item;
}

fn main() {}
