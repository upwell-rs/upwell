//! One request in flight, driven step by step.
//!
//! A [`TestCall`] opens its scope the first time something needs it, as the HTTP protocol does,
//! and copies its [`TestHead`] into the scope once, at the first point that reads it:
//!
//! 1. when the scope opens, if the opening reads the head: the entry's plan builds or reaches a
//!    component that depends on it, or, without an entry, the eager set does;
//! 2. at an [`inject`](TestCall::inject) of something that reads it and the opening did not;
//! 3. when a [`handle`](TestCall::handle) to the scope is handed out, since a handle can
//!    resolve anything later.
//!
//! [`captures`](TestCall::captures) counts the copies, so a test reads back whether one
//! happened.

use std::future::Future;
use std::sync::Arc;

use upwell_app::{Opening, RunError, Seeds, TryScopeWork};
use upwell_core::{EntryKey, Scope};
use upwell_di::context::{InvocationContext, TargetRef};
use upwell_di::{FromContainer, ScopeContainer};

use super::driver::TestSession;
use super::scopes::{TestRequest, TestTarget};
use super::seeds::TestHead;

/// A request on a [`TestSession`] whose scope opens on first use.
pub struct TestCall<'s> {
    session: &'s TestSession,
    entry: Option<EntryKey>,
    seeds: Option<Seeds>,
    head: TestHead,
    scope: Option<Arc<ScopeContainer>>,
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

    /// Whether the request scope is open.
    pub fn is_open(&self) -> bool {
        self.scope.is_some()
    }

    /// Opens the request scope unless it is open, and returns it.
    ///
    /// It opens under the connection with the call's seeds, building what the entry's plan
    /// lists, or with no entry only the eager set, and copies the head when that opening reads
    /// it.
    ///
    /// # Errors
    ///
    /// When the entry is unknown or runs in another scope, a seed has no slot, or a component
    /// the opening builds fails.
    pub async fn open(&mut self) -> upwell_app::Result<Arc<ScopeContainer>> {
        if let Some(scope) = &self.scope {
            return Ok(Arc::clone(scope));
        }

        let requests = self.session.requests();
        let entry = self.entry.map(|key| requests.entry(key)).transpose()?;
        let opening = match &entry {
            Some(entry) => Opening::Entry(entry),
            None => Opening::OnDemand,
        };
        let seeds = self.seeds.take().unwrap_or_default();
        let mut captured = false;
        let head = &self.head;
        let opened = requests
            .builder(TestRequest)
            .under(self.session.scope())
            .seeds(seeds)
            .open_with_bound_seed(opening, || {
                captured = true;

                head.clone()
            })
            .await?;
        let scope = opened.into_container();

        self.captures += usize::from(captured);
        self.scope = Some(Arc::clone(&scope));

        Ok(scope)
    }

    /// Resolves `H` from the request scope, opened first if needed. When `H` reads the head
    /// and nothing copied it yet, the head is copied now, as it is at this point.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open), and when `H` fails to resolve, such as a component the entry
    /// does not declare under [`deny_unplanned`](upwell_app::AppBuilder::deny_unplanned).
    pub async fn inject<H: FromContainer>(&mut self) -> upwell_app::Result<H> {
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

    /// The request scope, opened first if needed, with the head copied now unless something
    /// copied it before.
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
    /// scope once it is open, or with the scope pending under the connection before.
    pub async fn enter<F: Future>(&self, future: F) -> F::Output {
        self.context().enter(future).await
    }

    /// Opens the scope, copies the head unless something did, and runs `work` in it, resolving
    /// its targets from the scope inside the call's invocation context, as a protocol's
    /// handler does.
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

    /// The call's invocation context, binding the request scope when it opens inside it.
    fn context(&self) -> InvocationContext {
        let context = self
            .session
            .requests()
            .context(TargetRef::from_static(&TestTarget));

        match &self.scope {
            Some(scope) => context.with_scope(Arc::clone(scope)),
            None => context.with_pending_scope(
                TestRequest::KEY,
                Some(Arc::clone(self.session.scope().container())),
            ),
        }
    }
}
