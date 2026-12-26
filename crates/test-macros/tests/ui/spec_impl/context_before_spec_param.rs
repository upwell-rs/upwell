use upwell::component;
use upwell_test_macros::{test_handlers, test_spec};

/// A spec with one operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;
}

/// A component.
#[component]
struct Audit;

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    async fn record(
        &self,
        audit: upwell_test_utils::protocol::spec::Inject<std::sync::Arc<Audit>>,
        #[context] other: std::sync::Arc<Audit>,
        amount: u32,
    ) -> u32 {
        let _ = (audit, other);

        amount
    }
}

/// Needs the implementation, which is there in spite of the errors above.
fn serve(ledger: impl LedgerApi) {
    let _ = ledger;
}

fn main() {
    serve(Ledger);
}
