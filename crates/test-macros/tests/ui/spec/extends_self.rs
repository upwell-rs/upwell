use upwell_test_macros::test_spec;

/// A generic spec.
#[test_spec]
trait Crud<T: Send + 'static> {
    #[op]
    async fn create(&self, item: T) -> u8;
}

/// A spec that extends it for itself.
#[test_spec(extends(Crud<Self>))]
trait NodeApi: Crud<Self> {}

fn main() {}
