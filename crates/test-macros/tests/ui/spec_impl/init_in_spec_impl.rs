use upwell_test_macros::{test_handlers, test_spec};

/// A spec with a required and a provided operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32;

    #[op]
    async fn describe(&self) -> String {
        String::new()
    }
}

/// An implementation of the spec.
struct Ledger;

#[test_handlers]
impl LedgerApi for Ledger {
    #[init]
    fn open() -> Self {
        Self
    }

    async fn record(&self, amount: u32) -> u32 {
        amount
    }
}

/// Needs the implementation, which is there in spite of the error above.
fn serve(ledger: impl LedgerApi) {
    let _ = ledger;
}

fn main() {
    serve(Ledger);
}
