//! The implementations of specs that the program links in.

use std::any::Any;

use upwell_di::linkme;

use super::routes::{TestOpRoute, TestRoutes};

/// Every spec implementation of the program. `#[test_handlers]` on an `impl Spec for T` block adds
/// one, and [`TestSpecServer::serve`](super::TestSpecServer::serve) reads them.
#[linkme::distributed_slice]
#[linkme(crate = upwell_di::linkme)]
pub static SPEC_IMPLS: [TestSpecImpl];

/// The registration of one implementation of a spec: its address, and its routes with the type
/// erased.
#[derive(Clone, Copy)]
pub struct TestSpecImpl {
    address: &'static str,
    routes: &'static (dyn Any + Send + Sync),
}

impl TestSpecImpl {
    /// Registers the implementation `T` of the spec that `routes` is the registration constant of,
    /// under `address`.
    #[must_use]
    pub const fn new<T: 'static>(routes: &'static TestRoutes<T>, address: &'static str) -> Self {
        Self { address, routes }
    }

    /// The routes, if this is an implementation by `T`.
    fn routes<T: 'static>(&self) -> Option<TestRoutes<T>> {
        self.routes.downcast_ref().copied()
    }
}

/// The routes of every spec that `T` implements, each with the path clients call it at.
pub(super) fn routes_of<T: 'static>() -> impl Iterator<Item = (String, &'static TestOpRoute<T>)> {
    SPEC_IMPLS.iter().flat_map(|registered| {
        registered
            .routes::<T>()
            .unwrap_or_default()
            .iter()
            .map(|route| (format!("{}.{}", registered.address, route.name()), route))
    })
}
