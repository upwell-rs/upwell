//! Reach follows the providers each edge selects: a requirement of one qualified provider is
//! checked only against the openers whose entries select that provider.

use upwell_core::{Cardinality, DependencyDescriptor, ResolutionMode};
use upwell_di::ComponentFactoryDescriptor;

use super::*;
use crate::entry::EntryDescriptor;
use crate::test_support::{dependency, planned_provider, unbuilt_factories};
use crate::{Error, ScopeBoundary, ScopeParent, ScopeTopology};

/// The trait both greeters provide.
trait Greeter: Send + Sync {}

/// The provider qualified `stomp`, which requires [`Identity`].
struct StompGreeter;

/// The provider qualified `json`, which requires nothing.
struct JsonGreeter;

/// A message component selecting the `json` greeter.
struct JsonHandler;

/// The targets an entry injects, as [`EntryDescriptor::targets`] stores them.
type Targets = fn() -> Vec<DependencyDescriptor>;

static BOUNDARIES: [ScopeBoundary; 1] = [ScopeBoundary::new::<Session>(&[ScopeParent::Root])];

const STOMP_ENTRY: &str = "ws/stomp.greet";
const JSON_ENTRY: &str = "ws/json.greet";

fn greeter(cardinality: Cardinality, qualifier: Option<&'static str>) -> DependencyDescriptor {
    DependencyDescriptor {
        qualifier,
        ..dependency(
            "greeter",
            TypeDescriptor::of::<dyn Greeter>("Greeter"),
            cardinality,
            ResolutionMode::Eager,
        )
    }
}

fn stomp_greeter() -> Vec<DependencyDescriptor> {
    vec![greeter(Cardinality::One, Some("stomp"))]
}

fn json_greeter() -> Vec<DependencyDescriptor> {
    vec![greeter(Cardinality::One, Some("json"))]
}

fn json_handler() -> Vec<DependencyDescriptor> {
    vec![dependency(
        "handler",
        TypeDescriptor::of::<JsonHandler>("JsonHandler"),
        Cardinality::One,
        ResolutionMode::Eager,
    )]
}

fn every_greeter() -> Vec<DependencyDescriptor> {
    vec![greeter(Cardinality::Collection, None)]
}

fn keyed_greeters() -> Vec<DependencyDescriptor> {
    vec![greeter(Cardinality::Keyed, None)]
}

fn identity_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("stomp-greeter", || vec![dependency(
        "identity",
        TypeDescriptor::of::<Identity>("Identity"),
        Cardinality::One,
        ResolutionMode::Eager,
    )])()
}

fn json_greeter_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("json-handler", json_greeter)()
}

fn empty_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("json-greeter", Vec::new)()
}

fn key(key: &'static str) -> EntryKey {
    EntryKey::new(key).expect("a valid entry key")
}

fn entry(name: &'static str, targets: Targets) -> EntryDescriptor {
    EntryDescriptor {
        key: key(name),
        scope: Session::KEY,
        targets,
        owner: None,
        source: None,
    }
}

/// An app whose `STOMP_ENTRY` selects the `stomp` greeter and is opened by an endpoint seeding
/// [`Identity`], and whose `JSON_ENTRY` injects `json_targets` and is opened by an endpoint
/// seeding nothing.
fn registry(json_targets: Targets) -> AppRegistry {
    let greeter = TypeDescriptor::of::<dyn Greeter>("Greeter");
    let stomp = TypeDescriptor::of::<StompGreeter>("StompGreeter");
    let json = TypeDescriptor::of::<JsonGreeter>("JsonGreeter");
    let handler = TypeDescriptor::of::<JsonHandler>("JsonHandler");
    let mut registry = AppRegistry {
        components: vec![
            slot(),
            ComponentDescriptor::manual("stomp-greeter", "StompGreeter", stomp, Session::KEY)
                .with_factories(identity_factory),
            ComponentDescriptor::manual("json-greeter", "JsonGreeter", json, Session::KEY)
                .with_factories(empty_factory),
            ComponentDescriptor::manual("json-handler", "JsonHandler", handler, Session::KEY)
                .with_factories(json_greeter_factory),
        ],
        ..AppRegistry::default()
    };

    registry.add_provider(planned_provider(greeter, stomp, "stomp", false));
    registry.add_provider(planned_provider(greeter, json, "json", false));
    registry.add_entry(entry(STOMP_ENTRY, stomp_greeter));
    registry.add_entry(entry(JSON_ENTRY, json_targets));
    registry.declare_opener(OpenerSeeds {
        entries: Some(vec![key(STOMP_ENTRY)]),
        ..opener(
            "stomp endpoint",
            vec![TypeDescriptor::of::<Identity>("Identity")],
        )
    });
    registry.declare_opener(OpenerSeeds {
        entries: Some(vec![key(JSON_ENTRY)]),
        ..opener("json endpoint", Vec::new())
    });

    registry
}

fn validate(json_targets: Targets) -> crate::Result<()> {
    let topology = ScopeTopology::new(&BOUNDARIES)
        .prepare()
        .expect("the test topology prepares");

    registry(json_targets).validate_with_scope_topology(&topology)
}

fn is_missing_in_json_endpoint(result: &crate::Result<()>) -> bool {
    matches!(
        result,
        Err(Error::SeedClaim(SeedClaimError::OpenerWithoutSeed {
            opener,
            consumer: SeedConsumer::Component { id: "stomp-greeter", .. },
            ..
        })) if opener == "json endpoint"
    )
}

#[test]
fn a_qualified_edge_reaches_only_the_provider_it_selects() {
    let cases: [(&str, Targets); 2] = [("entry", json_greeter), ("component", json_handler)];

    for (name, json_targets) in cases {
        let result = validate(json_targets);

        assert!(
            result.is_ok(),
            "the json endpoint never builds the stomp greeter over a {name} edge: {result:?}"
        );
    }
}

#[test]
fn an_unseeded_opener_selecting_the_seeded_provider_is_rejected() {
    let cases: [(&str, Targets); 3] = [
        ("qualified", stomp_greeter),
        ("collection", every_greeter),
        ("keyed", keyed_greeters),
    ];

    for (name, json_targets) in cases {
        let result = validate(json_targets);

        assert!(
            is_missing_in_json_endpoint(&result),
            "a {name} edge from the json entry builds the stomp greeter: {result:?}"
        );
    }
}
