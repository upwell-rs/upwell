//! The values the test protocol seeds into its scopes: a connection's [`TestPeer`] and a
//! request's [`TestHead`].
//!
//! Each has a factory-less slot in its scope, declared by a manual descriptor the protocol
//! registers, so components depend on them by value like on RPC's `PeerInfo` or HTTP's
//! `RequestMeta`.

use std::collections::BTreeMap;

use upwell_core::{Scope, TypeDescriptor};
use upwell_di::{ComponentDescriptor, Injectable, Provided, Wiring};

use super::scopes::{TestConnection, TestRequest};

/// The peer of one test connection, seeded into every [`TestConnection`] instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestPeer {
    /// The connection's number, unique per driver.
    pub id: u64,
}

/// The head of one test request: named values a step may change before something reads it.
///
/// It plays the part of an HTTP request head. A request copies it into its scope only when
/// something reads it, so a test can tell when the copy happened by what the copy holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestHead {
    values: BTreeMap<String, String>,
}

impl TestHead {
    /// An empty head.
    pub fn new() -> Self {
        Self::default()
    }

    /// The head with `name` set to `value`.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.insert(name, value);

        self
    }

    /// Sets `name` to `value`.
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.values.insert(name.into(), value.into());
    }

    /// The value of `name`, if set.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
}

impl Injectable for TestPeer {
    type Target = TestPeer;
    type Stored = Self;

    fn into_stored(self) -> Self {
        self
    }

    fn from_stored(stored: &Self) -> Self {
        stored.clone()
    }
}

impl Injectable for TestHead {
    type Target = TestHead;
    type Stored = Self;

    fn into_stored(self) -> Self {
        self
    }

    fn from_stored(stored: &Self) -> Self {
        stored.clone()
    }
}

/// The protocol seeds both, so a component depending on them passes `di-check`.
impl Provided<TestPeer> for Wiring {}

impl Provided<TestHead> for Wiring {}

/// The slot of [`TestPeer`] in [`TestConnection`].
pub(super) static PEER_DESCRIPTOR: ComponentDescriptor = ComponentDescriptor::manual(
    "__upwell_test_peer",
    "TestPeer",
    TypeDescriptor::of::<TestPeer>("TestPeer"),
    TestConnection::KEY,
);

/// The slot of [`TestHead`] in [`TestRequest`].
pub(super) static HEAD_DESCRIPTOR: ComponentDescriptor = ComponentDescriptor::manual(
    "__upwell_test_head",
    "TestHead",
    TypeDescriptor::of::<TestHead>("TestHead"),
    TestRequest::KEY,
);
