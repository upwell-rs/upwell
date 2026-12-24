use upwell::spec::CallableWith;
use upwell_test_macros::test_spec;

/// A spec with an operation that no client calls.
#[test_spec]
trait LedgerApi {
    #[server_only]
    async fn compact(&self);
}

/// Something that is no transport.
struct Silent;

impl CallableWith<Silent> for ledger_api::Compact {}

fn main() {}
