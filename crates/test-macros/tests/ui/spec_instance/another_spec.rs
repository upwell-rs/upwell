use upwell::spec::{SpecClient as _, SpecDescriptor, SpecInstance};
use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::TestTransport;

/// A spec with an operation.
#[test_spec]
trait HealthApi {
    #[op]
    async fn check(&self) -> bool;
}

/// A spec with an operation at the same path under one address.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn check(&self) -> bool;
}

/// An implementation of the other spec, written by hand.
struct Ledger;

impl SpecInstance for Ledger {
    const SPEC: &'static SpecDescriptor = &ledger_api::SPEC;
}

fn main() {
    let transport = TestTransport::new();
    let _ = HealthApiClientAt::<Ledger, _>::new(TestTransport::new());
    let _ = HealthApiClientAt::<Ledger, TestTransport, _>::over(&transport);
}
