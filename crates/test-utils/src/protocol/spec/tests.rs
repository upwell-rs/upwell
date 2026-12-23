//! Tests of routes written by hand, without the spec macro.

use std::convert::Infallible;

use super::*;
use crate::TestEnvironment;
use crate::protocol::{TestApp, TestDriver, TestHead};

/// An implementation with a fixed offset.
struct Adder(u32);

const ADD: TestOpRoute<Adder> = TestOpRoute::new("add", |adder, cx, input| {
    Box::pin(async move {
        let (left, right) = input.take::<(u32, u32)>()?;
        let has_head = cx.scope().extract::<TestHead>().await.is_ok();
        let sum = left + right + adder.0;

        assert!(has_head, "a call's request scope holds a head");

        Ok(TestMessage::new(Ok::<u32, Infallible>(sum)))
    })
});

/// Runs `check` with a call opened on a fresh application.
async fn with_call<F>(check: F)
where
    F: AsyncFnOnce(TestSpecCall),
{
    let environment = TestEnvironment::new("upwell-test-spec-");
    let app = TestApp::builder("test-spec")
        .config_source(environment.config())
        .directories(environment.directories())
        .build()
        .await
        .expect("the app builds");
    let driver = TestDriver::new(app.runtime()).expect("the test scopes are declared");
    let session = driver.connect().await.expect("a connection opens");
    let call = TestSpecCall::open(&session)
        .await
        .expect("the call's scope opens");

    check(call).await;
}

#[tokio::test]
async fn a_route_calls_its_operation_in_the_calls_scope() {
    with_call(async |mut cx| {
        let sum = ADD.call(&Adder(10), &mut cx, (1u32, 2u32)).await;

        assert_eq!(ADD.name(), "add");
        assert_eq!(sum, Ok(Ok::<u32, Infallible>(13)));
    })
    .await;
}

#[tokio::test]
async fn a_route_rejects_values_of_another_type() {
    with_call(async |mut cx| {
        let input = ADD
            .call::<_, u32, Infallible>(&Adder(0), &mut cx, ("one",))
            .await
            .expect_err("the input is no pair of numbers");
        let output = ADD
            .call::<_, String, Infallible>(&Adder(0), &mut cx, (1u32, 2u32))
            .await
            .expect_err("the output is no string");

        assert_eq!(input.to_string(), "the message is not a `(u32, u32)`");
        assert!(output.to_string().contains("String"));
    })
    .await;
}
