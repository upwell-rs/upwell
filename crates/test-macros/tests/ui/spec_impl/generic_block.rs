use std::sync::Mutex;

use upwell_test_macros::{test_handlers, test_spec};

/// The shape of an API that stores values.
#[test_spec]
trait Crud<T: Send + 'static> {
    #[op]
    async fn create(&self, item: T) -> usize;
}

/// A store of any value.
struct Store<T>(Mutex<Vec<T>>);

#[test_handlers]
impl<T: Send + 'static> Crud<T> for Store<T> {
    async fn create(&self, item: T) -> usize {
        let mut items = self.0.lock().expect("the lock is not poisoned");

        items.push(item);

        items.len()
    }
}

fn main() {}
