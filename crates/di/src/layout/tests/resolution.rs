//! Entry plans pick the slots of an edge resolved through its own handle with that edge's
//! resolution mode, so a deferred edge reaches the scoped provider validation selects for it
//! rather than the transient primary an eager edge would take.

use super::*;
use crate::layout::UnplannedConstruction;

/// An inner component reaching `Marker` through a deferred edge.
struct Watcher;

fn deferred_marker() -> DependencyDescriptor {
    dependency(
        "Marker",
        marker(),
        Cardinality::One,
        ResolutionMode::Deferred,
    )
}

fn watcher() -> ComponentDescriptor {
    scoped_component!(Watcher, "watcher", Inner::KEY, || vec![deferred_marker()])
}

/// The fixture with the transient `Fresh` as the primary `Marker` and the inner `Handler`
/// as the only scoped one.
fn transient_primary() -> Fixture {
    let mut fixture = Fixture::new();

    fixture.providers = vec![
        provider::<Fresh>(marker(), "fresh", true),
        provider::<Handler>(marker(), "handler", false),
    ];

    fixture
}

fn slot(layout: &SlotLayout, ty: TypeId) -> SlotIdx {
    layout.slot_of(ty).expect("the inner scope holds the type")
}

#[test]
fn a_deferred_target_declares_the_scoped_provider_beside_a_transient_primary() {
    let fixture = transient_primary();
    let selection = fixture.selection(&[]);
    let layout = fixture
        .inner(&selection, &[fixture.handler])
        .expect("the inner scope plans");
    let handler = slot(&layout, TypeId::of::<Handler>());

    let plan = layout.plan_entry(
        &[deferred_marker()],
        &selection,
        reach,
        UnplannedConstruction::Deny,
    );

    assert!(
        !plan.builds(handler),
        "a deferred target builds nothing up front"
    );
    assert!(
        plan.declared()[handler.index()],
        "the deferred target declares the scoped provider it selects"
    );
}

#[test]
fn a_deferred_edge_builds_the_scoped_provider_beside_a_transient_primary() {
    let fixture = transient_primary();
    let selection = fixture.selection(&[watcher()]);
    let layout = fixture
        .inner(&selection, &[fixture.handler, watcher()])
        .expect("the inner scope plans");
    let handler = slot(&layout, TypeId::of::<Handler>());
    let watcher = slot(&layout, TypeId::of::<Watcher>());

    let plan = layout.plan_entry(
        &[eager::<Watcher>("Watcher", Cardinality::One)],
        &selection,
        reach,
        UnplannedConstruction::Deny,
    );

    assert!(matches!(
        sources(&layout, watcher.index())[..],
        [DepRef::Unplanned]
    ));
    assert!(plan.builds(watcher));
    assert!(
        plan.builds(handler),
        "the scoped provider the deferred edge hydrates from is built with its consumer"
    );
}

#[test]
fn an_eager_edge_still_takes_the_transient_primary() {
    let fixture = transient_primary();
    let selection = fixture.selection(&[]);
    let layout = fixture
        .inner(&selection, &[fixture.handler])
        .expect("the inner scope plans");
    let handler = slot(&layout, TypeId::of::<Handler>());

    let plan = layout.plan_entry(
        &[on_marker(Cardinality::One)],
        &selection,
        reach,
        UnplannedConstruction::Deny,
    );

    assert!(
        !plan.declared()[handler.index()],
        "an eager edge resolves to the transient primary, which holds no slot"
    );
}

#[test]
fn layouts_whose_edges_differ_only_in_resolution_plan_entries_differently() {
    let fixture = transient_primary();
    let lazy_watcher = scoped_component!(Watcher, "watcher", Inner::KEY, || vec![dependency(
        "Marker",
        marker(),
        Cardinality::One,
        ResolutionMode::Lazy,
    )]);
    let deferred_selection = fixture.selection(&[watcher()]);
    let lazy_selection = fixture.selection(&[lazy_watcher]);

    let deferred = fixture
        .inner(&deferred_selection, &[fixture.handler, watcher()])
        .expect("the deferred-consuming scope plans");
    let lazy = fixture
        .inner(&lazy_selection, &[fixture.handler, lazy_watcher])
        .expect("the lazy-consuming scope plans");

    assert!(
        !deferred.plans_entries_like(&lazy),
        "a deferred and a lazy edge on one trait may select different slots"
    );
}
