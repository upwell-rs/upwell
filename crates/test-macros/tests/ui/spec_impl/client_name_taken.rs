use upwell_test_macros::{test_handlers, test_spec};

/// A spec with an operation.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// A type with the name that the client of [`Service`] is given.
struct ServiceClient;

/// An implementation whose client has a name that is taken.
struct Service;

#[test_handlers(client = ServiceClient)]
impl HealthApi for Service {
    async fn check(&self) -> bool {
        true
    }
}

fn main() {}
