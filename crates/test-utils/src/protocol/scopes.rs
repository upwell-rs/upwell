//! The two scopes the test protocol opens and the invocation target its calls run as.
//!
//! The ranks, parents and generations match the RPC protocol's `Connection` and `Request`, so a
//! test ported from RPC keeps its meaning: `root -> connection -> request`.

use upwell_app::{OpensUnder, ScopeBoundary, ScopeParent, ScopeTopology};
use upwell_core::{Scope, ScopeGenerations, ScopeId, Singleton};
use upwell_di::context::InvocationTarget;

/// A session scope: one connection between a test client and the application. It outlives
/// the requests made on it, so it ranks above [`TestRequest`].
pub struct TestConnection;

/// A request scope: one call made on a [`TestConnection`].
pub struct TestRequest;

impl Scope for TestConnection {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "upwell-test/connection");
    const RANK: u8 = 200;
    const NAME: &'static str = "TestConnection";
    const GENERATIONS: ScopeGenerations = ScopeGenerations::Durable;
}

impl Scope for TestRequest {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "upwell-test/request");
    const RANK: u8 = 100;
    const NAME: &'static str = "TestRequest";
}

impl OpensUnder<Singleton> for TestConnection {}

impl OpensUnder<TestConnection> for TestRequest {}

static BOUNDARIES: [ScopeBoundary; 2] = [
    ScopeBoundary::new::<TestConnection>(&[ScopeParent::Root]),
    ScopeBoundary::new::<TestRequest>(&[ScopeParent::of::<TestConnection>()]),
];

/// The test protocol's topology: `root -> connection -> request`.
pub const SCOPE_TOPOLOGY: ScopeTopology = ScopeTopology::new(&BOUNDARIES);

/// One test call, as the invocation context of its work sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestTarget;

impl InvocationTarget for TestTarget {}
