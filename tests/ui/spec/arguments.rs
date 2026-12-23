use upwell_test_macros::test_spec;

#[test_spec(bogus = 1)]
trait LedgerApi {}

#[test_spec(id = 3)]
trait HealthApi {}

fn main() {}
