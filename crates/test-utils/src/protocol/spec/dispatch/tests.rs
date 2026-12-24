use upwell_app::AppBuilder;
use upwell_core::{Scope, TypeDescriptor};
use upwell_di::{
    BoxedComponent, ComponentConstructionContext, ComponentDescriptor, ComponentFactoryDescriptor,
    ComponentFactoryRole, ScopedConstruction,
};

use super::super::harness::with_registered_session;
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
    let mut answer = None;

    with_registered_session("test-spec", register, async |session| {
        let server = SpecServer::new(Arc::new(Adder(10)), session);

        answer = Some(server.dispatch(path, request).await);
    })
    .await;

    answer.expect("the call was made")
}

#[tokio::test]
async fn a_call_reaches_the_operation_at_its_path() {
    let answer = dispatch("Adder.add", TestMessage::new((1_u32, 2_u32)))
        .await
        .expect("the operation is registered");
    let Ok(sum) = answer else {
        panic!("the operation cannot fail");
    };

    assert_eq!(sum.take::<u32>(), Ok(13));
}

#[tokio::test]
async fn a_call_to_an_unknown_path_names_the_path() {
    let error = dispatch("Adder.subtract", TestMessage::new((1_u32, 2_u32)))
        .await
        .err()
        .expect("no operation is registered");

    assert_eq!(
        error.to_string(),
        "no operation is registered at `Adder.subtract`"
    );
    assert!(error.source().is_none());
}

#[tokio::test]
async fn a_request_that_does_not_fit_keeps_its_cause() {
    let error = dispatch("Adder.add", TestMessage::new("one"))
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
        "Adder.add",
        TestMessage::new((1_u32, 2_u32)),
    )
    .await
    .err()
    .expect("the request scope does not open");

    assert!(matches!(error, TestDispatchError::Scope(_)));
    assert!(error.source().is_some());
}
