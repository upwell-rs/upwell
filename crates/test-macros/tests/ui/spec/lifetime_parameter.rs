use upwell_test_macros::test_spec;

/// A spec trait with a lifetime parameter.
#[test_spec]
trait NoteApi<'a, T> {
    #[op]
    async fn add(&self, note: T) -> u8;
}

fn main() {}
