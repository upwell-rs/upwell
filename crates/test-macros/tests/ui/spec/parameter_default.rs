use upwell_test_macros::test_spec;

/// A spec trait whose parameters have a default.
#[test_spec]
trait PageApi<T = u8, const N: usize = 4> {
    #[op]
    async fn page(&self, first: T) -> [u8; N];
}

fn main() {}
