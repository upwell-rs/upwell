use std::rc::Rc;

use upwell_test_macros::{test_handlers, test_spec};

/// The shape of an API that stores values.
#[test_spec]
trait Crud<T: Send + 'static> {
    #[op]
    async fn create(&self, item: T) -> usize;
}

/// A store.
struct Store;

#[test_handlers]
impl Crud<Rc<u8>> for Store {
    async fn create(&self, item: Rc<u8>) -> usize {
        usize::from(*item)
    }
}

fn main() {}
