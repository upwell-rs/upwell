use upwell_test_macros::test_spec;

/// A spec with an argument no spec takes.
#[test_spec(bogus = 1)]
trait LedgerApi {}

/// A spec whose id is not a string.
#[test_spec(id = 3)]
trait HealthApi {}

fn main() {}
