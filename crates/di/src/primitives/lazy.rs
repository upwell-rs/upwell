//! `Lazy<H>`: a dependency resolved on first use from the scope that captured it.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use arc_swap::ArcSwapOption;
use tokio::sync::Mutex as AsyncMutex;
use upwell_core::{DependencyDescriptor, ResolutionMode};

use crate::construct::short_name;
use crate::container::{Construction, ScopeResolverSlot};
use crate::error::Error;
use crate::{ComponentConstructionContext, FromContainer, ScopeContainer};

/// A cloneable, strongly cached dependency resolved from the consumer's scope.
///
/// A factory may await its lazy dependency while it runs, unless building the target needs the
/// component the factory builds, through any dependency a component on the way declares, its
/// lazy and deferred ones included. Such a request could never finish and fails with
/// [`Error::ConstructionCycle`], also when several tasks each build a part of the cycle.
///
/// A transient component is built anew for every request, so its factory may await a dependency
/// that leads back to it as long as it stops doing so. Builds nested in each other may hold
/// up to 8 repeats, counted together over all components among them, and the next repeat fails
/// with the same error. The limit counts repeats, not depth, so a cycle of a few dozen components
/// can exhaust the thread's stack before reaching it.
///
/// That check follows the factory's own task. Work the factory moves to another task, for
/// example with `tokio::spawn`, is not known to belong to it: if the factory awaits that work
/// and the work needs the factory's component, both wait forever.
pub struct Lazy<H> {
    inner: Arc<LazyInner<H>>,
}

struct LazyInner<H> {
    scope: ScopeResolverSlot,
    resolver: LazyResolver<H>,
    value: ArcSwapOption<H>,
    initializing: AsyncMutex<()>,
}

type LazyResolver<H> = Arc<
    dyn Fn(Arc<ScopeContainer>) -> Pin<Box<dyn Future<Output = crate::Result<H>> + Send>>
        + Send
        + Sync,
>;

impl<H> Clone for Lazy<H> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<H> Lazy<H>
where
    H: FromContainer + Clone + Send + Sync + 'static,
{
    pub(crate) fn capture(scope: ScopeResolverSlot) -> Self {
        Self {
            inner: Arc::new(LazyInner {
                scope,
                resolver: Arc::new(|scope| Box::pin(async move { scope.extract::<H>().await })),
                value: ArcSwapOption::empty(),
                initializing: AsyncMutex::new(()),
            }),
        }
    }

    /// Returns the cached value without resolving it.
    pub fn get(&self) -> Option<H> {
        self.inner.value.load_full().map(|value| (*value).clone())
    }

    /// Resolves normally from the captured scope and replaces the cache.
    ///
    /// # Errors
    ///
    /// The error of the failed resolution; [`Error::ConstructionCycle`] when called from a
    /// factory whose component the target needs.
    pub async fn create(&self) -> crate::Result<H> {
        let scope = self.inner.scope.resolve()?;
        let value = (self.inner.resolver)(scope).await?;

        self.inner.value.store(Some(Arc::new(value.clone())));

        Ok(value)
    }

    /// Returns the cached value or initializes it once among concurrent callers.
    ///
    /// # Errors
    ///
    /// As [`create`](Self::create).
    pub async fn get_or_create(&self) -> crate::Result<H> {
        if let Some(value) = self.get() {
            return Ok(value);
        }

        let initializing = &self.inner.initializing;
        let construction = Construction::of_lazy(initializing, H::dependency().name);
        let _waiting = construction.wait(None)?;
        let _guard = initializing.lock().await;

        if let Some(value) = self.get() {
            return Ok(value);
        }

        construction.run(self.create()).await
    }
}

impl<T> Lazy<Arc<T>>
where
    T: ?Sized + Send + Sync + 'static,
{
    pub(crate) fn capture_qualified(scope: ScopeResolverSlot, qualifier: &'static str) -> Self {
        Self {
            inner: Arc::new(LazyInner {
                scope,
                resolver: Arc::new(move |scope| {
                    Box::pin(async move {
                        scope
                            .resolve_qualified::<Arc<T>>(qualifier)
                            .await?
                            .ok_or(Error::MissingComponent(short_name::<T>()))
                    })
                }),
                value: ArcSwapOption::empty(),
                initializing: AsyncMutex::new(()),
            }),
        }
    }
}

impl<H> FromContainer for Lazy<H>
where
    H: FromContainer + Clone + Send + Sync + 'static,
{
    fn dependency() -> DependencyDescriptor {
        let mut dependency = H::dependency();

        dependency.resolution = ResolutionMode::Lazy;
        dependency.observation = upwell_core::DependencyObservation::Snapshot;

        dependency
    }

    async fn from_container(cx: &ComponentConstructionContext) -> crate::Result<Self> {
        Ok(Self::capture(cx.resolver_slot()))
    }

    fn ready_at(cx: &ComponentConstructionContext, _index: usize) -> Option<crate::Result<Self>> {
        Some(Ok(Self::capture(cx.resolver_slot())))
    }
}
