//! A qualified edge selects only providers matching its qualifier, never the component its
//! type names directly.

use super::*;

/// An edge on the concrete component [`Near`] qualified by a name no provider has.
fn qualified_near(resolution: ResolutionMode, optional: bool) -> DependencyDescriptor {
    DependencyDescriptor {
        optional,
        qualifier: Some("absent"),
        ..dependency(
            "near",
            TypeDescriptor::of::<Near>("Near"),
            Cardinality::One,
            resolution,
        )
    }
}

fn components() -> [ComponentDescriptor; 2] {
    [
        component::<Consumer>("consumer", factory).with_scope(NearScope::KEY),
        component::<Near>("near", factory).with_scope(NearScope::KEY),
    ]
}

fn registry(components: &[ComponentDescriptor]) -> ComponentRegistry {
    ComponentRegistry {
        components: components.to_vec(),
        providers: Vec::new(),
    }
}

#[test]
fn a_qualified_edge_on_a_registered_component_selects_nothing() {
    let components = components();
    let registry = registry(&components);

    for resolution in [
        ResolutionMode::Eager,
        ResolutionMode::Deferred,
        ResolutionMode::Fresh,
    ] {
        let selected = registry
            .selected_dependencies_with_scope_reachability(
                &components[0],
                &qualified_near(resolution, true),
                &components,
                reaches,
            )
            .expect("dependency selection validates");

        assert!(
            selected.is_empty(),
            "a {resolution:?} qualified edge selected its direct component"
        );
    }
}

#[test]
fn a_qualified_edge_on_a_registered_component_is_missing_unless_optional() {
    let components = components();
    let model = registry(&components)
        .provider_selection_model(&components)
        .expect("selection model builds");
    let consumer = DependencyConsumer {
        id: "test/consumer",
        scope: NearScope::KEY,
    };
    let fault = |dependency: DependencyDescriptor| {
        model
            .dependency_fault(&dependency, consumer, reaches, |_, _| false)
            .expect("the edge has a per-edge outcome")
    };

    for resolution in [ResolutionMode::Eager, ResolutionMode::Deferred] {
        assert_eq!(
            fault(qualified_near(resolution, false)),
            Some(DependencyFault::Missing),
            "a required {resolution:?} qualified edge is not satisfied by its direct component"
        );
        assert_eq!(
            fault(qualified_near(resolution, true)),
            None,
            "an optional {resolution:?} qualified edge naming no provider resolves to `None`"
        );
    }
}
