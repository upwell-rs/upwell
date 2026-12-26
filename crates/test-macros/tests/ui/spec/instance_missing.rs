use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::TestTransport;

/// A spec with an operation.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// A type that names no implementation.
struct Nobody;

fn main() {
    let _ = HealthApiClientAt::<Nobody, _>::new(TestTransport::new());
}
