//! One request on the test protocol: its `TestRequest` scope opened under one connection, as a
//! protocol opens it, and its handler's injections read from it. No wire format is involved.

use std::sync::Arc;

use upwell_app::{App, EntryDescriptor};
use upwell_config::{ConfigManager, Dynamic};
use upwell_core::{EntryKey, Scope};
use upwell_test_utils::protocol::{TestDriver, TestProtocol, TestRequest, TestSession};

use crate::Clock;
use crate::alloc::Delta;
use crate::roster::{Scoped, UNUSED, per_call, roster, runtime};

/// What a request handler injects.
#[derive(Clone, Copy, PartialEq)]
enum Handler {
    /// Nothing.
    Hello,
    /// `Arc<Scoped<0>>`, a request-scoped component.
    Scoped,
    /// `Arc<Clock>`, a singleton.
    Clock,
}

impl Handler {
    const ALL: [Self; 3] = [Self::Hello, Self::Scoped, Self::Clock];

    fn key(self) -> EntryKey {
        let key = match self {
            Self::Hello => "app/contract-hello",
            Self::Scoped => "app/contract-scoped",
            Self::Clock => "app/contract-clock",
        };

        EntryKey::new(key).expect("contract entry keys are valid")
    }

    fn entry(self) -> EntryDescriptor {
        match self {
            Self::Hello => EntryDescriptor::new::<TestRequest, ()>(self.key()),
            Self::Scoped => EntryDescriptor::new::<TestRequest, (Arc<Scoped<0>>,)>(self.key()),
            Self::Clock => EntryDescriptor::new::<TestRequest, (Arc<Clock>,)>(self.key()),
        }
    }

    /// Whether an app with `count` request-scoped components can serve this handler.
    fn served_with(self, count: usize) -> bool {
        self != Self::Scoped || count > 0
    }
}

/// An app on the test protocol with `count` request-scoped components and one open connection.
struct Requests {
    _app: App<TestProtocol>,
    session: TestSession,
}

impl Requests {
    async fn build(count: usize) -> Self {
        let builder = App::<TestProtocol>::builder("request-allocation-contracts")
            .config_source(ConfigManager::<Dynamic>::empty())
            .with_component(Clock);
        let builder = roster(TestRequest::KEY, count)
            .iter()
            .fold(builder, |builder, component| {
                builder.component_descriptor(component)
            });
        let app = Handler::ALL
            .into_iter()
            .filter(|handler| handler.served_with(count))
            .fold(builder, |builder, handler| {
                builder.entry_descriptor(handler.entry())
            })
            .build()
            .await
            .expect("the contract app builds");
        let session = TestDriver::new(app.runtime())
            .expect("the test protocol's scopes are declared")
            .connect()
            .await
            .expect("the connection opens");

        Self { _app: app, session }
    }

    /// Begins a request to `handler` and runs its injections, as a protocol's handler does: a
    /// request whose entry plans nothing keeps its container closed until something needs it.
    async fn request(&self, handler: Handler) -> bool {
        let mut call = self.session.request().entry(handler.key()).start();

        match handler {
            Handler::Hello => call.begin().await.is_ok(),
            Handler::Scoped => call.inject::<Arc<Scoped<0>>>().await.is_ok(),
            Handler::Clock => call.inject::<Arc<Clock>>().await.is_ok(),
        }
    }
}

/// What one request to `handler` allocates in an app with `count` request-scoped components.
fn measured(count: usize, handler: Handler) -> Delta {
    let runtime = runtime();
    let requests = runtime.block_on(Requests::build(count));
    per_call(&runtime, || requests.request(handler))
}

#[test]
fn unused_request_scoped_components_cost_a_request_nothing() {
    let without = measured(0, Handler::Hello);
    let with_unused = measured(UNUSED, Handler::Hello);

    assert_eq!(with_unused, without);
}

#[test]
fn a_request_injecting_one_component_costs_its_plan_not_the_scope() {
    let alone = measured(1, Handler::Scoped);
    let among_unused = measured(1 + UNUSED, Handler::Scoped);

    assert_eq!(
        among_unused, alone,
        "{UNUSED} unused request-scoped components changed what a request injecting one allocates"
    );
}

/// Opening a request scope's container always allocates, so a request whose entry plans nothing
/// and that reads only a singleton, which opens none, makes as many allocations as one
/// injecting nothing.
#[test]
fn a_request_injecting_a_singleton_opens_no_scope() {
    let hello = measured(UNUSED, Handler::Hello);
    let clock = measured(UNUSED, Handler::Clock);

    assert_eq!(clock.allocations, hello.allocations);
}
