use upwell::spec::{SpecClient as _, SpecDescriptor, SpecInstance};
use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::TestTransport;

/// A spec with an operation.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// A generic spec, which has one descriptor for all its arguments.
#[test_spec]
trait Crud<T: Send + 'static> {
    #[op]
    async fn create(&self, item: T);
}

/// An implementation of each spec, written by hand.
struct Users;

impl SpecInstance for Users {
    const SPEC: &'static SpecDescriptor = &health_api::SPEC;
    const ADDRESS: &'static str = "users";
}

/// An implementation of the generic spec, written by hand.
struct Stored;

impl SpecInstance for Stored {
    const SPEC: &'static SpecDescriptor = &crud::SPEC;
}

fn main() {
    let transport = TestTransport::new();
    let _ = HealthApiClient::new(TestTransport::new());
    let _ = HealthApiClient::<TestTransport, _>::over(&transport);
    let _ = HealthApiClientAt::<Users, _>::new(TestTransport::new());
    let _ = HealthApiClientAt::<Users, TestTransport, _>::over(&transport);
    let _ = CrudClient::<u8, _>::new(TestTransport::new());
    let _ = CrudClientAt::<u8, Stored, _>::new(TestTransport::new());
}
