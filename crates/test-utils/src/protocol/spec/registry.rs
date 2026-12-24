//! The implementations of specs that the program links in.

use std::any::Any;

use upwell_di::linkme;

use super::routes::{TestOpRoute, TestRoutes};

/// Every spec implementation of the program. `#[test_handlers]` on an `impl Spec for T` block adds
/// one, and [`TestTransport::serving`](super::TestTransport::serving) reads them.
#[linkme::distributed_slice]
#[linkme(crate = upwell_di::linkme)]
pub static SPEC_IMPLS: [TestSpecImpl];

/// The registration of one implementation of a spec: its routes, with the type erased.
#[derive(Clone, Copy)]
pub struct TestSpecImpl {
    routes: &'static (dyn Any + Send + Sync),
}

impl TestSpecImpl {
    /// Registers the implementation `T` of the spec that `routes` is the registration constant of.
    #[must_use]
    pub const fn new<T: 'static>(routes: &'static TestRoutes<T>) -> Self {
        Self { routes }
    }

    /// The routes, if this is an implementation by `T`.
    fn routes<T: 'static>(&self) -> Option<TestRoutes<T>> {
        self.routes.downcast_ref().copied()
    }
}

/// The routes at `path` of the specs that `T` implements.
pub(super) fn routes_at<T: 'static>(path: &str) -> impl Iterator<Item = &'static TestOpRoute<T>> {
    SPEC_IMPLS
        .iter()
        .filter_map(TestSpecImpl::routes::<T>)
        .flatten()
        .filter(move |route| route.path() == path)
}
