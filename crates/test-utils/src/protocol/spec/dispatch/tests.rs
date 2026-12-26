use std::pin::Pin;

use upwell_app::AppBuilder;
use upwell_core::{Scope, TypeDescriptor};
use upwell_di::{
    BoxedComponent, ComponentConstructionContext, ComponentDescriptor, ComponentFactoryDescriptor,
    ComponentFactoryRole, FromContainer, ScopedConstruction, linkme,
};

use super::super::call::TestSpecCall;
use super::super::harness::with_registered_session;
use super::super::registry::{SPEC_IMPLS, TestSpecImpl};
use super::super::routes::TestRoutes;
use super::super::tests::Adder;
use super::*;
use crate::protocol::{TestProtocol, TestRequest};

/// A component of the request scope that never builds.
struct Broken;

/// [`Broken`], built on every opening of the request scope.
static BROKEN: ComponentDescriptor = ComponentDescriptor {
    factories: broken_factories,
    construction: ScopedConstruction::Eager,
    ..ComponentDescriptor::manual(
        "test-spec-broken",
        "Broken",
        TypeDescriptor::of::<Broken>("Broken"),
        TestRequest::KEY,
    )
};

fn broken_factories() -> &'static [ComponentFactoryDescriptor] {
    const {
        &[ComponentFactoryDescriptor {
            id: "test-spec-broken",
            construct: fail_to_build,
            construct_ready: None,
            dependencies: Vec::new,
            role: ComponentFactoryRole::Explicit,
            scopes: &[],
        }]
    }
}

fn fail_to_build(
    _cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = upwell_di::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async { Err(upwell_di::Error::MissingComponent("broken")) })
}

/// A component that nothing registers.
struct Absent;

/// An implementation whose routes answer although their context parameters do not resolve.
struct Fallback;

/// Asks `cx` for a value of the type `H`, and goes on without it when it does not resolve.
async fn attempt<H: FromContainer + Send>(cx: &mut TestSpecCall) {
    tokio::select! {
        biased;

        _ = cx.context::<H>() => {}
        () = std::future::ready(()) => {}
    }
}

const FALLBACK_ROUTES: TestRoutes<Fallback> = &[
    TestOpRoute::<Fallback>::new("once", |_, cx, _| {
        Box::pin(async move {
            attempt::<Arc<Broken>>(cx).await;

            Ok(TestMessage::answer(Ok::<u32, ()>(7)))
        })
    }),
    TestOpRoute::<Fallback>::new("twice", |_, cx, _| {
        Box::pin(async move {
            attempt::<Arc<Broken>>(cx).await;
            attempt::<Arc<Absent>>(cx).await;

            Ok(TestMessage::answer(Ok::<u32, ()>(7)))
        })
    }),
];

#[linkme::distributed_slice(SPEC_IMPLS)]
#[linkme(crate = linkme)]
#[allow(unsafe_code)]
static FALLBACK: TestSpecImpl = TestSpecImpl::new::<Fallback>(&FALLBACK_ROUTES, "fallback");

/// Sends `request` to the operation at `path` of a served [`Adder`] with the offset 10.
async fn dispatch(path: &str, request: TestMessage) -> Result<TestAnswer, TestDispatchError> {
    dispatch_in(AppBuilder::auto_discover, path, request).await
}

/// [`dispatch`] in an application that has what `register` adds to it.
async fn dispatch_in(
    register: impl FnOnce(AppBuilder<TestProtocol>) -> AppBuilder<TestProtocol>,
    path: &str,
    request: TestMessage,
) -> Result<TestAnswer, TestDispatchError> {
    dispatch_to(Adder(10), register, path, request).await
}

/// [`dispatch_in`] with `implementation` served.
async fn dispatch_to<T: Send + Sync + 'static>(
    implementation: T,
    register: impl FnOnce(AppBuilder<TestProtocol>) -> AppBuilder<TestProtocol>,
    path: &str,
    request: TestMessage,
) -> Result<TestAnswer, TestDispatchError> {
    let mut answer = None;

    with_registered_session("test-spec", register, async |session| {
        let server = TestSpecServer::new(session).serve(Arc::new(implementation));

        answer = Some(server.dispatch(path, request).await);
    })
    .await;

    answer.expect("the call was made")
}

#[tokio::test]
async fn a_call_reaches_the_operation_at_its_path() {
    let answer = dispatch("adder.add", TestMessage::new((1_u32, 2_u32)))
        .await
        .expect("the operation is registered");
    let Ok(sum) = answer else {
        panic!("the operation cannot fail");
    };

    assert_eq!(sum.take::<u32>(), Ok(13));
}

#[tokio::test]
async fn a_call_to_an_unknown_path_names_the_path() {
    let error = dispatch("adder.subtract", TestMessage::new((1_u32, 2_u32)))
        .await
        .err()
        .expect("no operation is registered");

    assert_eq!(
        error.to_string(),
        "no operation is registered at `adder.subtract`"
    );
    assert!(error.source().is_none());
}

#[tokio::test]
async fn a_request_that_does_not_fit_keeps_its_cause() {
    let error = dispatch("adder.add", TestMessage::new("one"))
        .await
        .err()
        .expect("the request is no pair of numbers");
    let cause = error.source().map(ToString::to_string);

    assert_eq!(cause.as_deref(), Some("the message is not a `(u32, u32)`"));
}

#[tokio::test]
async fn a_call_whose_scope_does_not_open_keeps_its_cause() {
    let error = dispatch_in(
        |builder| builder.component_descriptor(&BROKEN),
        "adder.add",
        TestMessage::new((1_u32, 2_u32)),
    )
    .await
    .err()
    .expect("the request scope does not open");

    assert!(matches!(error, TestDispatchError::Scope(_)));
    assert!(error.source().is_some());
}

#[tokio::test]
async fn an_answer_after_a_context_parameter_did_not_resolve_is_dropped() {
    let answer = dispatch_to(
        Fallback,
        AppBuilder::auto_discover,
        "fallback.once",
        TestMessage::new(()),
    )
    .await;

    assert!(matches!(answer, Err(TestDispatchError::Context(_))));
}

#[tokio::test]
async fn a_second_context_parameter_that_does_not_resolve_keeps_the_first_error() {
    let answer = dispatch_to(
        Fallback,
        AppBuilder::auto_discover,
        "fallback.twice",
        TestMessage::new(()),
    )
    .await;
    let Err(TestDispatchError::Context(error)) = answer else {
        panic!("a context parameter did not resolve");
    };
    let message = error.to_string();

    assert!(message.contains("Broken"), "{message}");
    assert!(!message.contains("Absent"), "{message}");
}

#[tokio::test]
#[should_panic(expected = "Adder` is already served")]
async fn a_server_refuses_a_type_that_it_serves_already() {
    with_registered_session("test-spec", AppBuilder::auto_discover, async |session| {
        let _ = TestSpecServer::new(session)
            .serve(Arc::new(Adder(1)))
            .serve(Arc::new(Adder(2)));
    })
    .await;
}
