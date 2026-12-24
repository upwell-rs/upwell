use upwell_test_macros::test_spec;

/// A spec with a codec, which is an argument of the protocols that have one.
#[test_spec(default_codec = codecs::Json)]
trait LedgerApi {}

fn main() {}
