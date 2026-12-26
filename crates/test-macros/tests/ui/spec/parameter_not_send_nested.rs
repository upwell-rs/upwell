use upwell_test_macros::test_spec;

/// A value that has a key.
trait Keyed {
    /// The key.
    type Key;
}

/// An entry of an index.
struct Entry<K, V>(K, V);

/// A parameter inside a type, beside one that has its bounds.
#[test_spec]
trait IndexApi<K, V>
where
    V: Send + 'static,
{
    #[op]
    async fn entry(&self) -> Entry<K, V>;
}

/// A parameter whose associated type is carried, and it is not itself.
#[test_spec]
trait KeyApi<T: Keyed> {
    #[op]
    async fn key(&self) -> Result<bool, T::Key>;
}

fn main() {}
