use upwell_test_macros::test_spec;

/// A spec that names its service twice.
#[test_spec(service = "ledger", service = "accounts")]
trait LedgerApi {}

fn main() {}
