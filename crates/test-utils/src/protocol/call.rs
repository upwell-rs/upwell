//! One request in flight, driven step by step.
//!
//! A [`TestCall`] begins its scope as the RPC protocol does, the first time something needs it:
//! with an entry whose plan builds nothing, its container waits until something resolves from
//! the scope that the plan did not pre-resolve, so a request that injects only singletons opens
//! none. It copies its [`TestHead`] into the container once, at the first point that reads it:
//!
//! 1. when the container opens, if the opening reads the head: the entry's plan builds or
//!    reaches a component that depends on it, or, without an entry, the eager set does;
//! 2. at an [`inject`](TestCall::inject) of something that reads it and the opening did not;
//! 3. when a [`handle`](TestCall::handle) to the scope is handed out, since a handle can
//!    resolve anything later.
//!
//! [`captures`](TestCall::captures) counts the copies, so a test reads back whether one
//! happened.

use std::future::Future;
use std::sync::Arc;

use upwell_app::{EntryScope, Opening, RunError, Seeds, TryScopeWork};
use upwell_core::{EntryKey, Scope};
use upwell_di::context::{InvocationContext, TargetRef};
use upwell_di::{FromContainer, ScopeContainer};

use super::driver::TestSession;
use super::scopes::{TestRequest, TestTarget};
use super::seeds::TestHead;

/// A request on a [`TestSession`] whose scope opens on first use.
#[must_use = "a started request does nothing until it is opened, injected from or run"]
pub struct TestCall<'s> {
    session: &'s TestSession,
    entry: Option<EntryKey>,
    seeds: Option<Seeds>,
    head: TestHead,
    scope: Option<EntryScope<TestRequest>>,
    captures: usize,
}

impl<'s> TestCall<'s> {
    pub(super) fn new(
        session: &'s TestSession,
        entry: Option<EntryKey>,
        seeds: Seeds,
        head: TestHead,
    ) -> Self {
        Self {
            session,
            entry,
            seeds: Some(seeds),
            head,
            scope: None,
            captures: 0,
        }
    }

    /// The request's head, to change before something reads it.
    pub fn head_mut(&mut self) -> &mut TestHead {
        &mut self.head
    }

    /// How many times the head was copied into the scope: zero or one.
    pub fn captures(&self) -> usize {
        self.captures
    }

    /// Whether the request scope's container is open.
    pub fn is_open(&self) -> bool {
        self.scope.as_ref().is_some_and(EntryScope::is_open)
    }

    /// Begins the request scope unless it has begun, as a protocol does when a request
    /// arrives, and returns it.
    ///
    /// It begins under the connection with the call's seeds. With an entry whose plan builds
    /// nothing, the container waits for the first resolution the plan did not pre-resolve;
    /// with any other entry it opens at once, building what the plan lists, and without an
    /// entry it opens building only the eager set. An opening that reads the head copies it.
    ///
    /// # Errors
    ///
    /// When the entry is unknown or runs in another scope, a seed has no slot, or a component
    /// the opening builds fails.
    pub async fn begin(&mut self) -> upwell_app::Result<&EntryScope<TestRequest>> {
        if self.scope.is_none() {
            let scope = self.open_scope().await?;

            self.scope = Some(scope);
        }

        Ok(self.scope.as_ref().expect("the scope has begun"))
    }

    /// Opens the request scope's container unless it is open, and returns it: the scope
    /// begins as [`begin`](Self::begin) says, and a waiting container opens now.
    ///
    /// # Errors
    ///
    /// As [`begin`](Self::begin), and when a waiting container fails to open.
    pub async fn open(&mut self) -> upwell_app::Result<Arc<ScopeContainer>> {
        let container = self.begin().await?.container().await?;

        Ok(Arc::clone(container))
    }

    /// Resolves `H` from the request scope, begun first if needed. A target the entry's plan
    /// pre-resolved outside the scope, such as a singleton, is read without opening the
    /// container; anything else opens it. When `H` reads the head and nothing copied it yet,
    /// the head is copied now, as it is at this point.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open), and when `H` fails to resolve, such as a component the entry
    /// does not declare under [`deny_unplanned`](upwell_app::AppBuilder::deny_unplanned).
    pub async fn inject<H: FromContainer>(&mut self) -> upwell_app::Result<H> {
        if let Some(planned) = self.begin().await?.read_planned::<H>() {
            return Ok(planned);
        }

        let scope = self.open().await?;
        let mut captured = false;
        let head = &self.head;
        let resolved = scope
            .extract_seeding::<H, TestHead>(|| {
                captured = true;

                head.clone()
            })
            .await;

        self.captures += usize::from(captured);

        Ok(resolved?)
    }

    /// The request scope's container, opened first if needed, with the head copied now unless
    /// something copied it before.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open), and when a factory builds [`TestHead`].
    pub async fn handle(&mut self) -> upwell_app::Result<Arc<ScopeContainer>> {
        let scope = self.open().await?;
        let mut captured = false;

        scope.ensure_seed(|| {
            captured = true;

            self.head.clone()
        })?;
        self.captures += usize::from(captured);

        Ok(scope)
    }

    /// Runs `future` in the call's invocation context: with the request scope as its innermost
    /// scope once its container is open, or with the scope pending under the connection
    /// before, so a container that opens inside it binds into it.
    pub async fn enter<F: Future>(&self, future: F) -> F::Output {
        self.context().enter(future).await
    }

    /// Opens the scope's container, copies the head unless something did, and runs `work` in
    /// it, resolving its targets from the container inside the call's invocation context, as
    /// a protocol's handler does. The work resolves its targets from the container, so the
    /// container opens even when the entry's plan builds nothing.
    ///
    /// # Errors
    ///
    /// [`RunError::Scope`] when the scope fails to open or a target fails to resolve, and
    /// [`RunError::Work`] with the work's own error.
    pub async fn run<W, Targets>(mut self, work: W) -> Result<W::Output, RunError<W::Error>>
    where
        W: TryScopeWork<Targets>,
    {
        let scope = self.handle().await.map_err(RunError::Scope)?;
        let context = self.context();

        match context.enter(work.call(&scope)).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(error)) => Err(RunError::Work(error)),
            Err(error) => Err(RunError::Scope(error)),
        }
    }

    /// Begins the scope: deferred or opened for the entry, or opened on demand without one.
    async fn open_scope(&mut self) -> upwell_app::Result<EntryScope<TestRequest>> {
        let requests = self.session.requests();
        let entry = self.entry.map(|key| requests.entry(key)).transpose()?;
        let builder = requests
            .builder(TestRequest)
            .under(self.session.scope())
            .seeds(self.seeds.take().unwrap_or_default());
        let mut captured = false;
        let head = &self.head;
        let source = || {
            captured = true;

            head.clone()
        };
        let scope = match &entry {
            Some(entry) => {
                builder
                    .open_when_needed_with_bound_seed(entry, source)
                    .await?
            }
            None => {
                let opened = builder
                    .open_with_bound_seed(Opening::OnDemand, source)
                    .await?;

                EntryScope::from_container(opened.into_container())
            }
        };

        self.captures += usize::from(captured);

        Ok(scope)
    }

    /// The call's invocation context, binding the request scope when it opens inside it.
    fn context(&self) -> InvocationContext {
        let context = self
            .session
            .requests()
            .context(TargetRef::from_static(&TestTarget));

        match &self.scope {
            Some(scope) => scope.establish(context),
            None => context.with_pending_scope(
                TestRequest::KEY,
                Some(Arc::clone(self.session.scope().container())),
            ),
        }
    }
}
