//! A crate that declares the `server` feature alone and names the client of an implementation.

use upwell_test_macros::test_handlers;

/// An implementation of the spec.
pub struct Health;

#[test_handlers(client = pub HealthClient)]
impl spec_crate::HealthApi for Health {
    async fn check(&self) -> bool {
        true
    }
}
