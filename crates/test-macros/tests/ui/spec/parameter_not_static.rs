use upwell_test_macros::test_spec;

/// A parameter that is `Send` and may borrow.
#[test_spec]
trait Crud<T: Send> {
    #[op]
    async fn create(&self, item: T) -> bool;
}

fn main() {}
