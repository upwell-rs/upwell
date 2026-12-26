use upwell_test_macros::test_spec;

/// A spec with an `unsafe` operation.
#[test_spec]
trait LedgerApi {
    #[op]
    async unsafe fn reset(&self);
}

/// A spec with an operation that has an ABI.
#[test_spec]
trait StoreApi {
    #[op]
    async extern "C" fn reset(&self);
}

fn main() {}
