//! A `Current` edge may be a `Scoped<S, T>` accessor, which reads from the instance of an
//! enclosing scope its descriptor does not name: reach follows every provider such an accessor
//! could select, so a closer provider never hides a farther one's seed requirements.

use upwell_core::{Cardinality, DependencyDescriptor, ResolutionMode};
use upwell_di::ComponentFactoryDescriptor;

use super::*;
use crate::entry::EntryDescriptor;
use crate::test_support::{dependency, planned_provider, unbuilt_factories};
use crate::{Error, ScopeBoundary, ScopeParent, ScopeTopology};

/// The trait the connection and the message both provide.
trait Greeter: Send + Sync {}

/// The connection's greeter, which requires [`Identity`].
struct ConnectionGreeter;

/// The message's greeter, which requires nothing.
struct MessageGreeter;

/// The connection scope, seeded with [`Identity`] by one of its openers.
struct Connection;

/// A second scope a [`Message`] may be opened under, which no greeter lives in.
struct Request;

/// The scope every entry under test resolves from.
struct Message;

impl Scope for Connection {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "test/seed-scoped-connection");
    const RANK: u8 = 50;
    const NAME: &'static str = "Connection";
}

impl Scope for Request {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "test/seed-scoped-request");
    const RANK: u8 = 45;
    const NAME: &'static str = "Request";
}

impl Scope for Message {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "test/seed-scoped-message");
    const RANK: u8 = 40;
    const NAME: &'static str = "Message";
}

/// The targets an entry injects, as [`EntryDescriptor::targets`] stores them.
type Targets = fn() -> Vec<DependencyDescriptor>;

/// A [`Message`] always opened under a [`Connection`].
static NESTED: [ScopeBoundary; 2] = [
    ScopeBoundary::new::<Connection>(&[ScopeParent::Root]),
    ScopeBoundary::new::<Message>(&[ScopeParent::of::<Connection>()]),
];

/// A [`Message`] opened under a [`Connection`] or a [`Request`], so the connection encloses
/// only some of its chains.
static SHARED: [ScopeBoundary; 3] = [
    ScopeBoundary::new::<Connection>(&[ScopeParent::Root]),
    ScopeBoundary::new::<Request>(&[ScopeParent::Root]),
    ScopeBoundary::new::<Message>(&[
        ScopeParent::of::<Connection>(),
        ScopeParent::of::<Request>(),
    ]),
];

const STOMP_ENTRY: &str = "ws/stomp.greet";
const JSON_ENTRY: &str = "ws/json.greet";

fn greeter(resolution: ResolutionMode) -> Vec<DependencyDescriptor> {
    vec![dependency(
        "greeter",
        TypeDescriptor::of::<dyn Greeter>("Greeter"),
        Cardinality::One,
        resolution,
    )]
}

fn current_greeter() -> Vec<DependencyDescriptor> {
    greeter(ResolutionMode::Current)
}

fn eager_greeter() -> Vec<DependencyDescriptor> {
    greeter(ResolutionMode::Eager)
}

fn connection_greeter() -> Vec<DependencyDescriptor> {
    vec![dependency(
        "greeter",
        TypeDescriptor::of::<ConnectionGreeter>("ConnectionGreeter"),
        Cardinality::One,
        ResolutionMode::Eager,
    )]
}

fn identity_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("connection-greeter", || vec![dependency(
        "identity",
        TypeDescriptor::of::<Identity>("Identity"),
        Cardinality::One,
        ResolutionMode::Eager,
    )])()
}

fn empty_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("message-greeter", Vec::new)()
}

fn key(key: &'static str) -> EntryKey {
    EntryKey::new(key).expect("a valid entry key")
}

fn entry(name: &'static str, scope: ScopeKey, targets: Targets) -> EntryDescriptor {
    EntryDescriptor {
        key: key(name),
        scope,
        targets,
        owner: None,
        source: None,
    }
}

/// An opener of [`Connection`] for `entry`, declaring `seeds`.
fn connection_opener(name: &str, entry: &'static str, seeds: Vec<TypeDescriptor>) -> OpenerSeeds {
    OpenerSeeds {
        opener: name.to_owned(),
        scope: Connection::KEY,
        seeds,
        entries: Some(vec![key(entry)]),
        roots: Vec::new(),
    }
}

/// An app whose connection entry `STOMP_ENTRY` injects the connection greeter and is opened by
/// an endpoint seeding [`Identity`], and whose message entry `JSON_ENTRY` injects
/// `json_targets` and is opened by an endpoint seeding nothing.
fn registry(json_targets: Targets) -> AppRegistry {
    let identity = TypeDescriptor::of::<Identity>("Identity");
    let greeter = TypeDescriptor::of::<dyn Greeter>("Greeter");
    let connection = TypeDescriptor::of::<ConnectionGreeter>("ConnectionGreeter");
    let message = TypeDescriptor::of::<MessageGreeter>("MessageGreeter");
    let mut registry = AppRegistry {
        components: vec![
            ComponentDescriptor::manual("identity", "Identity", identity, Connection::KEY),
            ComponentDescriptor::manual(
                "connection-greeter",
                "ConnectionGreeter",
                connection,
                Connection::KEY,
            )
            .with_factories(identity_factory),
            ComponentDescriptor::manual("message-greeter", "MessageGreeter", message, Message::KEY)
                .with_factories(empty_factory),
        ],
        ..AppRegistry::default()
    };

    registry.add_provider(planned_provider(greeter, connection, "connection", false));
    registry.add_provider(planned_provider(greeter, message, "message", false));
    registry.add_entry(entry(STOMP_ENTRY, Connection::KEY, connection_greeter));
    registry.add_entry(entry(JSON_ENTRY, Message::KEY, json_targets));
    registry.declare_opener(connection_opener(
        "stomp endpoint",
        STOMP_ENTRY,
        vec![identity],
    ));
    registry.declare_opener(connection_opener("json endpoint", JSON_ENTRY, Vec::new()));

    registry
}

fn validate(boundaries: &'static [ScopeBoundary], json_targets: Targets) -> crate::Result<()> {
    let topology = ScopeTopology::new(boundaries)
        .prepare()
        .expect("the test topology prepares");

    registry(json_targets).validate_with_scope_topology(&topology)
}

fn is_missing_in_json_endpoint(result: &crate::Result<()>) -> bool {
    matches!(
        result,
        Err(Error::SeedClaim(SeedClaimError::OpenerWithoutSeed {
            opener,
            consumer: SeedConsumer::Component { id: "connection-greeter", .. },
            ..
        })) if opener == "json endpoint"
    )
}

#[test]
fn a_current_edge_reaches_the_provider_an_enclosing_scope_selects() {
    let topologies: [(&str, &'static [ScopeBoundary]); 2] =
        [("nested", &NESTED), ("shared", &SHARED)];

    for (name, boundaries) in topologies {
        let result = validate(boundaries, current_greeter);

        assert!(
            is_missing_in_json_endpoint(&result),
            "a scoped accessor of the json entry may read the connection greeter in the {name} \
             topology: {result:?}"
        );
    }
}

#[test]
fn a_non_current_edge_reaches_only_the_provider_its_scope_selects() {
    let topologies: [(&str, &'static [ScopeBoundary]); 2] =
        [("nested", &NESTED), ("shared", &SHARED)];

    for (name, boundaries) in topologies {
        let result = validate(boundaries, eager_greeter);

        assert!(
            result.is_ok(),
            "the json entry's eager edge selects only the message greeter in the {name} \
             topology: {result:?}"
        );
    }
}
