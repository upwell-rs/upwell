//! A lowered operation behaves like the `async fn` it is written as: its body is coerced to the
//! return type, it holds its parameters until it ends, and the hidden items beside it neither warn
//! nor break in the user's crate.

use std::convert::Infallible;
use std::fmt::Debug;
use std::sync::{Arc, Mutex};

use upwell_test_macros::test_spec;
use upwell_test_utils::protocol::spec::{TestSpecCall, with_call};

/// The events of a test, in order.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<&'static str>>>);

impl Events {
    fn push(&self, event: &'static str) {
        self.0
            .lock()
            .expect("the events lock is not poisoned")
            .push(event);
    }

    fn take(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.0.lock().expect("the events lock is not poisoned"))
    }
}

/// A parameter that records when it is dropped.
struct Guard {
    name: &'static str,
    events: Events,
}

impl Guard {
    fn new(name: &'static str, events: &Events) -> Self {
        Self {
            name,
            events: events.clone(),
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.events.push(self.name);
    }
}

/// A value an operation returns as a trait object.
type Boxed = Box<dyn Debug + Send>;

/// A spec whose bodies need the return type of the operation.
#[test_spec]
trait CoercionApi {
    #[op]
    async fn tail(&self) -> Box<dyn Debug + Send> {
        Box::new(1u32)
    }

    #[op]
    async fn early(&self, early: bool) -> Boxed {
        if early {
            return Box::new("early");
        }

        Box::new(2u32)
    }

    #[op]
    async fn failing(
        &self,
        input: String,
    ) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
        Ok(input.parse::<u32>()?)
    }

    #[audited(Box::new(3u32))]
    async fn answered(&self) -> Boxed;
}

/// The implementation of the specs whose operations are provided.
struct Provided;

impl CoercionApi for Provided {
    async fn answered(&self) -> Boxed {
        Box::new("not called")
    }
}

#[tokio::test]
async fn a_body_is_coerced_to_the_return_type() {
    assert_eq!(format!("{:?}", Provided.tail().await), "1");
    assert_eq!(format!("{:?}", Provided.early(true).await), "\"early\"");
    assert_eq!(format!("{:?}", Provided.early(false).await), "2");
    assert_eq!(Provided.failing("7".to_owned()).await.ok(), Some(7));
    assert!(Provided.failing("seven".to_owned()).await.is_err());
}

#[tokio::test]
async fn a_dispatch_is_coerced_to_the_return_type() {
    with_call("spec-async-fn", async |mut cx| {
        let answer = Provided.__upwell_call_answered(&mut cx).await;

        assert_eq!(format!("{answer:?}"), "3");
        assert_eq!(format!("{:?}", Provided.answered().await), "\"not called\"");
    })
    .await;
}

/// A spec with operations that do not name their guards.
#[test_spec]
trait GuardedApi {
    fn events(&self) -> &Events;

    #[op]
    async fn work(&self, _first: Guard, _second: Guard) {
        self.events().push("started");
        tokio::task::yield_now().await;
        self.events().push("finished");
    }

    #[audited(self.events().push("answered"))]
    async fn dispatched(&self, _first: Guard, _second: Guard) {}
}

/// An implementation that records its events.
struct Guarded(Events);

impl GuardedApi for Guarded {
    fn events(&self) -> &Events {
        &self.0
    }
}

#[tokio::test]
async fn a_body_holds_the_parameters_it_does_not_name() {
    let guarded = Guarded(Events::default());
    let events = guarded.events();
    let future = guarded.work(Guard::new("first", events), Guard::new("second", events));

    assert!(events.take().is_empty());

    future.await;

    assert_eq!(events.take(), ["started", "finished", "second", "first"]);
}

#[tokio::test]
async fn a_dispatch_holds_the_parameters_it_does_not_name() {
    with_call("spec-async-fn", async |mut cx| {
        let guarded = Guarded(Events::default());
        let events = guarded.events();
        let future = guarded.__upwell_call_dispatched(
            &mut cx,
            Guard::new("first", events),
            Guard::new("second", events),
        );

        assert!(events.take().is_empty());

        future.await;

        assert_eq!(events.take(), ["answered", "second", "first"]);
    })
    .await;
}

/// Specs whose expansion must not warn.
mod warning_free {
    #![deny(warnings, clippy::pedantic, clippy::shadow_same)]
    #![allow(dead_code)]

    use upwell_test_macros::test_spec;

    /// A spec with deprecated operations.
    #[test_spec]
    pub trait DeprecatedApi {
        #[deprecated(since = "1.0.0")]
        #[op]
        async fn old(&self) -> u8;

        #[deprecated(since = "1.0.0")]
        #[audited]
        async fn dispatched(&self) -> u8;
    }

    /// A deprecated spec, with a sibling of a client method.
    #[test_spec]
    #[deprecated(since = "1.0.0")]
    pub trait RetiredApi {
        #[deprecated(since = "1.0.0")]
        #[tagged]
        async fn old(&self) -> u8;
    }

    /// A spec that extends a deprecated one.
    #[test_spec(extends(RetiredApi))]
    #[allow(deprecated)]
    pub trait SuccessorApi: RetiredApi {}

    /// A spec whose operations leave parameters unused, and never return.
    #[test_spec]
    pub trait UnusedApi {
        #[op]
        async fn underscored(&self, _note: String) {}

        #[op]
        async fn allowed(&self, #[allow(unused_variables)] note: String) {}

        #[op]
        async fn expected(&self, #[expect(unused_variables)] note: String) {}

        #[op]
        async fn required(&self, _note: String);

        #[op]
        async fn many(&self, a: u8, b: u8, c: u8, d: u8, e: u8, f: u8) -> u8;

        #[op]
        async fn named(&self, note: String) -> usize {
            note.len()
        }

        #[op]
        async fn missing(&self) -> u8 {
            todo!()
        }

        #[op]
        async fn endless(&self) {
            loop {
                tokio::task::yield_now().await;
            }
        }

        #[audited(1)]
        async fn dispatched(&self, note: String) -> u8;
    }

    /// A spec whose parameters set the levels of lints.
    #[test_spec]
    pub trait LintedApi {
        #[op]
        async fn renamed(&self, #[expect(non_snake_case)] userId: u32) -> u32 {
            userId
        }

        #[op]
        async fn typed(&self, #[expect(clippy::ptr_arg)] names: &'static Vec<u8>) -> usize {
            names.len()
        }

        #[op]
        async fn both(
            &self,
            #[expect(non_snake_case, unused_variables, reason = "a test")] userId: u32,
        ) {
        }

        #[op]
        async fn grouped(&self, #[expect(unused)] note: String) {}

        #[audited(1)]
        async fn denied(&self, #[deny(unused_variables)] note: String) -> u8 {
            u8::from(note.is_empty())
        }

        #[audited(1)]
        #[allow(non_snake_case)]
        async fn renamed_and_dispatched(&self, userId: u32) -> u8;

        #[audited(1)]
        async fn typed_and_dispatched(
            &self,
            #[expect(clippy::ptr_arg)] names: &'static Vec<u8>,
        ) -> usize {
            names.len()
        }
    }
}

/// Passes the operations of a spec through a declarative macro, so the user's `self` and the
/// generated one come from different expansions.
macro_rules! api {
    ($($operations:tt)*) => {
        /// A spec whose operations come from the caller of the macro.
        #[test_spec]
        trait PassedApi {
            $($operations)*
        }
    };
}

api! {
    #[op]
    async fn check(&self) -> bool;

    #[op]
    async fn provided(&self, expected: bool) -> bool {
        self.check().await == expected
    }

    #[audited]
    async fn dispatched(&self, expected: bool) -> bool {
        self.provided(expected).await
    }
}

impl PassedApi for Provided {
    async fn check(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn operations_passed_through_a_macro_resolve_their_receiver() {
    with_call("spec-async-fn", async |mut cx: TestSpecCall| {
        let [check, provided, dispatched] = <Provided as PassedApi>::__UPWELL_ROUTES else {
            panic!("the spec has three operations");
        };
        let checked = check.call(&Provided, &mut cx, ()).await;
        let provided = provided.call(&Provided, &mut cx, (true,)).await;
        let dispatched = dispatched.call(&Provided, &mut cx, (false,)).await;

        assert_eq!(checked, Ok(Ok::<bool, Infallible>(true)));
        assert_eq!(provided, Ok(Ok::<bool, Infallible>(true)));
        assert_eq!(dispatched, Ok(Ok::<bool, Infallible>(false)));
        assert_eq!(cx.audited(), ["dispatched(false,)"]);
    })
    .await;
}
