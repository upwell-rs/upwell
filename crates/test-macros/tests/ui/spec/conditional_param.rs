use upwell_test_macros::test_spec;

/// A spec with a parameter that may be compiled out.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn add(&self, #[cfg(unix)] extra: u8);
}

fn main() {}
