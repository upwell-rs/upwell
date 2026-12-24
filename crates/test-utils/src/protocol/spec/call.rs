//! The context an operation of a spec is called with.

use std::future;

use tokio::sync::oneshot;
use upwell_app::EntryScope;
use upwell_di::FromContainer;
use upwell_di::context::{InvocationContext, TargetRef};

use super::super::driver::TestSession;
use super::super::scopes::{TestRequest, TestTarget};
use super::super::seeds::TestHead;

/// The call context of the test protocol: one call of a spec's operation, in its own request
/// scope.
pub struct TestSpecCall {
    scope: EntryScope<TestRequest>,
    audited: Vec<String>,
    refusal: Option<oneshot::Sender<upwell_app::Error>>,
}

/// An operation's parameter that is injected from the call's request scope, as
/// `Inject(audit): Inject<Arc<Audit>>`, and not sent by the caller.
pub struct Inject<H>(pub H);

impl TestSpecCall {
    /// A call that runs in `scope`.
    pub fn new(scope: EntryScope<TestRequest>) -> Self {
        Self {
            scope,
            audited: Vec::new(),
            refusal: None,
        }
    }

    /// Opens a request scope with an empty head on `session`, for one call.
    ///
    /// # Errors
    ///
    /// When an eager component of the request scope fails to build.
    pub async fn open(session: &TestSession) -> upwell_app::Result<Self> {
        let opened = session
            .requests()
            .builder(TestRequest)
            .under(session.scope())
            .seed(TestHead::new())
            .open_on_demand()
            .await?;

        Ok(Self::new(EntryScope::from_container(
            opened.into_container(),
        )))
    }

    /// The request scope the call runs in.
    pub fn scope(&self) -> &EntryScope<TestRequest> {
        &self.scope
    }

    /// Records `entry` once the request scope answers with its head. The dispatch of an
    /// `#[audited]` operation awaits this before it goes on.
    ///
    /// # Panics
    ///
    /// When the request scope has no head.
    pub async fn audit(&mut self, entry: String) {
        self.scope
            .extract::<TestHead>()
            .await
            .expect("the request scope has a head");
        self.audited.push(entry);
    }

    /// The entries recorded by [`audit`](Self::audit), in order.
    pub fn audited(&self) -> &[String] {
        &self.audited
    }

    /// The value of a context parameter, resolved from the call's request scope.
    ///
    /// If it does not resolve, this never completes: the dispatcher learns why and drops the call.
    ///
    /// The future is declared `Send`, so that the operation's future is `Send` for a trait object
    /// such as `Arc<dyn Trait>` too.
    ///
    /// # Panics
    ///
    /// When the value does not resolve and no dispatcher listens, as in a call that a test makes
    /// itself.
    #[expect(
        clippy::manual_async_fn,
        reason = "the declared `Send` is part of the signature"
    )]
    pub fn context<H: FromContainer + Send>(&mut self) -> impl Future<Output = H> + Send {
        async move {
            match self.scope.extract::<H>().await {
                Ok(value) => value,
                Err(error) => {
                    self.refuse(error);

                    future::pending().await
                }
            }
        }
    }

    /// Why a context parameter of the call did not resolve, once one does not.
    pub(super) fn refused(&mut self) -> oneshot::Receiver<upwell_app::Error> {
        let (refusal, refused) = oneshot::channel();

        self.refusal = Some(refusal);

        refused
    }

    /// The invocation context of the call, a request on `session`.
    pub(super) fn invocation(&self, session: &TestSession) -> InvocationContext {
        let context = session
            .requests()
            .context(TargetRef::from_static(&TestTarget));

        self.scope.establish(context)
    }

    /// Tells the dispatcher that the call cannot run, or panics if none listens.
    fn refuse(&mut self, error: upwell_app::Error) {
        let unheard = match self.refusal.take() {
            Some(refusal) => refusal.send(error).err(),
            None => Some(error),
        };

        if let Some(error) = unheard {
            panic!("a context parameter did not resolve and no dispatcher listens: {error}");
        }
    }
}
