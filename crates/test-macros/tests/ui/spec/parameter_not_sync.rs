use std::sync::Arc;

use upwell_test_macros::test_spec;

/// A parameter that is `Send` and not `Sync`, carried itself and in an `Arc`.
#[test_spec]
trait SharedApi<T: Send + 'static> {
    #[op]
    async fn share(&self, item: T) -> Arc<T>;
}

fn main() {}
