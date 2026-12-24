use upwell_test_macros::test_spec;

/// A spec with an `unsafe` operation.
#[test_spec]
trait LedgerApi {
    async unsafe fn reset(&self);
}

/// A spec with an operation that has an ABI.
#[test_spec]
trait StoreApi {
    async extern "C" fn reset(&self);
}

fn main() {}
