
use upwell_test_macros::test_spec;

/// A spec with an operation that returns an anonymous type.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn name(&self) -> impl std::fmt::Display + Send + 'static;
}

/// A spec with an operation whose result holds an anonymous type.
#[test_spec]
trait StoreApi {
    #[op]
    async fn name(&self) -> Result<impl std::fmt::Display + Send + 'static, ()>;
}

fn main() {}
