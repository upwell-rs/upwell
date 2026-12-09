//! Optional edges order construction like required edges when their target exists. A
//! qualified edge's target exists only as a provider matching its qualifier.

use upwell_core::{Scope, ScopeId, Transient, TypeDescriptor};

use super::*;
use crate::test_support::provider;

/// A trait an optional qualified edge names.
struct Store;
/// A component that is never registered.
struct Unregistered;

/// A scope the consumers of these tests cannot reach.
struct Elsewhere;

impl Scope for Elsewhere {
    const ID: ScopeId = upwell_core::namespaced_id!(ScopeId, "test/order-elsewhere");
    const RANK: u8 = 1;
    const NAME: &'static str = "Elsewhere";
}

const STORE: TypeDescriptor = TypeDescriptor::of::<Store>("Store");

fn optional<T: 'static>() -> DependencyDescriptor {
    DependencyDescriptor {
        optional: true,
        ..dependency::<T>(ResolutionMode::Eager)
    }
}

fn optional_store(qualifier: &'static str) -> DependencyDescriptor {
    DependencyDescriptor {
        optional: true,
        qualifier: Some(qualifier),
        ..crate::test_support::dependency("store", STORE, Cardinality::One, ResolutionMode::Eager)
    }
}

fn a_optional_b_dependencies() -> Vec<DependencyDescriptor> {
    vec![optional::<B>()]
}

fn a_optional_store_dependencies() -> Vec<DependencyDescriptor> {
    vec![optional_store("b")]
}

fn a_optional_absent_dependencies() -> Vec<DependencyDescriptor> {
    vec![optional::<Unregistered>(), optional_store("absent")]
}

fn a_qualified_b_dependencies() -> Vec<DependencyDescriptor> {
    vec![DependencyDescriptor {
        qualifier: Some("absent"),
        ..optional::<B>()
    }]
}

fn a_qualified_b_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("static", a_qualified_b_dependencies, Default)()
}

fn a_optional_b_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("static", a_optional_b_dependencies, Default)()
}

fn a_optional_store_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("static", a_optional_store_dependencies, Default)()
}

fn a_optional_absent_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("static", a_optional_absent_dependencies, Default)()
}

fn c_to_transient_dependencies() -> Vec<DependencyDescriptor> {
    vec![dependency::<D>(ResolutionMode::Eager)]
}

fn c_to_transient_factory() -> &'static [ComponentFactoryDescriptor] {
    unbuilt_factories!("static", c_to_transient_dependencies, Default)()
}

fn selection_with(
    components: &[ComponentDescriptor],
    providers: Vec<crate::ProviderDescriptor>,
) -> ProviderSelectionModel {
    ComponentRegistry {
        components: components.to_vec(),
        providers,
    }
    .provider_selection_model(components)
    .expect("selection model validates")
}

fn sorted_ids(
    components: &[ComponentDescriptor],
    selection: &ProviderSelectionModel,
) -> Vec<&'static str> {
    topological_sort(components, &HashSet::new(), selection, |_, _| true)
        .expect("acyclic graph sorts")
        .into_iter()
        .map(|component| component.id)
        .collect()
}

#[test]
fn an_optional_edge_waits_for_its_present_target_whatever_the_registration_order() {
    let consumer_first = [
        component::<A>("a", a_optional_b_factory),
        component::<B>("b", leaf_factory),
    ];
    let target_first = [consumer_first[1], consumer_first[0]];

    assert_eq!(
        sorted_ids(&consumer_first, &selection(&consumer_first)),
        ["b", "a"]
    );
    assert_eq!(
        sorted_ids(&target_first, &selection(&target_first)),
        ["b", "a"]
    );
}

#[test]
fn an_optional_qualified_edge_waits_for_its_selected_provider() {
    let components = [
        component::<A>("a", a_optional_store_factory),
        component::<B>("b", leaf_factory),
    ];
    let selection = selection_with(&components, vec![provider::<B>(STORE, "b", false)]);

    assert_eq!(sorted_ids(&components, &selection), ["b", "a"]);
}

#[test]
fn an_optional_edge_of_a_transient_recipe_orders_its_consumer() {
    let components = [
        component::<C>("c", c_to_transient_factory),
        component::<B>("b", leaf_factory),
    ];
    let transient = component::<D>("d", a_optional_b_factory).with_scope(Transient::KEY);
    let mut registered = components.to_vec();

    registered.push(transient);

    let selection = selection(&registered);

    assert_eq!(sorted_ids(&components, &selection), ["b", "c"]);
}

#[test]
fn an_optional_edge_without_a_target_imposes_no_wait() {
    let components = [
        component::<A>("a", a_optional_absent_factory),
        component::<B>("b", leaf_factory),
    ];
    let selection = selection_with(&components, vec![provider::<B>(STORE, "b", false)]);

    assert_eq!(sorted_ids(&components, &selection), ["a", "b"]);
}

#[test]
fn an_optional_qualified_edge_on_a_component_no_provider_names_imposes_no_wait() {
    let components = [
        component::<A>("a", a_qualified_b_factory),
        component::<B>("b", b_eager_factory),
    ];
    let selection = selection(&components);

    assert_eq!(
        sorted_ids(&components, &selection),
        ["a", "b"],
        "a qualified edge never selects the component its type names, so A and B form no cycle"
    );
}

#[test]
fn a_cycle_through_an_optional_edge_is_a_dependency_cycle() {
    let components = [
        component::<A>("a", a_optional_b_factory),
        component::<B>("b", b_eager_factory),
    ];
    let selection = selection(&components);

    let sorted = topological_sort(&components, &HashSet::new(), &selection, |_, _| true);

    assert!(
        matches!(sorted, Err(Error::DependencyCycle(_))),
        "an optional edge does not break a construction cycle"
    );
}

#[test]
fn an_optional_edge_on_an_unreachable_target_imposes_no_wait() {
    let consumer = [component::<A>("a", a_optional_b_factory)];
    let mut registered = consumer.to_vec();

    registered.push(component::<B>("b", leaf_factory).with_scope(Elsewhere::KEY));

    let selection = selection(&registered);

    let sorted = topological_sort(&consumer, &HashSet::new(), &selection, |from, to| {
        from == to
    })
    .expect("an unreachable optional target imposes no wait");

    assert_eq!(sorted.len(), 1);
}
