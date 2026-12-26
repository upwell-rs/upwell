use upwell_test_macros::test_spec;

/// A spec that names its protocol twice.
#[test_spec(protocol = "rpc", protocol = "http")]
trait LedgerApi {}

fn main() {}
