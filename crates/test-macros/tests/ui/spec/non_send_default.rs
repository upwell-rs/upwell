use std::rc::Rc;

use upwell_test_macros::test_spec;

/// A spec whose default body holds a value that is not `Send` across an await.
#[test_spec]
trait LedgerApi {
    #[op]
    async fn record(&self, amount: u32) -> u32 {
        let shared = Rc::new(amount);

        std::future::ready(()).await;

        *shared
    }
}

fn main() {}
