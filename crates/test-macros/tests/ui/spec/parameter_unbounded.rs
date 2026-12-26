use upwell_test_macros::test_spec;

/// A parameter without any bound, which several operations carry.
#[test_spec]
trait Crud<T> {
    #[op]
    async fn create(&self, item: T) -> bool;

    #[op]
    async fn first(&self) -> Option<T>;
}

fn main() {}
