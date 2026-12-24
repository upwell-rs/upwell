use upwell_test_macros::protocol_less_spec;

/// A spec that no protocol lowers.
#[protocol_less_spec]
trait LedgerApi {
    async fn record(&self, amount: u32) -> u32;
}

fn main() {}
