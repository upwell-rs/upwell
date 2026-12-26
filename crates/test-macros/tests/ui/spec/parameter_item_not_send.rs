use upwell_test_macros::test_spec;

/// A value that has an id.
trait HasId {
    /// The id.
    type Id;
}

/// A parameter that has its bounds, beside an associated type of it that lacks them.
#[test_spec]
trait IdApi<T: HasId + Send + 'static> {
    #[op]
    async fn id(&self, item: T) -> T::Id;
}

/// A parameter and its associated type, which both lack the bounds.
#[test_spec]
trait LooseApi<T: HasId> {
    #[op]
    async fn id(&self, item: T) -> T::Id;
}

fn main() {}
