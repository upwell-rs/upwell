//! Tests of routes written by hand, without the spec macro.

use std::convert::Infallible;

use upwell_di::linkme;

use super::*;
use crate::protocol::TestHead;

/// An implementation with a fixed offset.
pub(super) struct Adder(pub(super) u32);

const ADD: TestOpRoute<Adder> = TestOpRoute::<Adder>::new("add", |adder, cx, input| {
    Box::pin(async move {
        let (left, right) = input.take::<(u32, u32)>()?;
        let has_head = cx.scope().extract::<TestHead>().await.is_ok();
        let sum = left + right + adder.0;

        assert!(has_head, "a call's request scope holds a head");

        Ok(TestMessage::answer(Ok::<u32, Infallible>(sum)))
    })
})
.at("Adder.add");

#[linkme::distributed_slice(SPEC_IMPLS)]
#[linkme(crate = linkme)]
#[allow(unsafe_code)]
static ADDER: TestSpecImpl = TestSpecImpl::new::<Adder>(&ROUTES);

const ROUTES: TestRoutes<Adder> = &[ADD];

#[tokio::test]
async fn a_route_calls_its_operation_in_the_calls_scope() {
    with_call("test-spec", async |mut cx| {
        let sum = ADD.call(&Adder(10), &mut cx, (1u32, 2u32)).await;

        assert_eq!(ADD.name(), "add");
        assert_eq!(ADD.path(), "Adder.add");
        assert_eq!(sum, Ok(Ok::<u32, Infallible>(13)));
    })
    .await;
}

#[tokio::test]
async fn a_route_rejects_values_of_another_type() {
    with_call("test-spec", async |mut cx| {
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
