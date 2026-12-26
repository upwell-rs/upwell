use upwell_test_macros::test_spec;

/// A parameter that is `'static` and not `Send`.
#[test_spec]
trait Crud<T: 'static> {
    #[op]
    async fn create(&self, item: T) -> bool;
}

fn main() {}
