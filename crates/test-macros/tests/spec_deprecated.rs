//! A deprecated spec is implemented without a warning by a block that allows it.

#![deny(deprecated)]

use upwell_test_macros::{test_handlers, test_spec};

/// A spec that is on its way out.
#[test_spec]
#[deprecated]
trait LegacyApi {
    /// Whether the service answers.
    #[op]
    async fn check(&self) -> bool;
}

/// Implements the deprecated spec.
struct Service;

#[test_handlers]
#[allow(deprecated)]
impl LegacyApi for Service {
    async fn check(&self) -> bool {
        true
    }
}

#[tokio::test]
#[allow(deprecated)]
async fn a_deprecated_spec_is_implemented_by_a_block_that_allows_it() {
    assert!(LegacyApi::check(&Service).await);
}
