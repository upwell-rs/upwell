//! An optional qualified edge on a registered component that no provider names: validated,
//! ordered, planned absent and resolved to `None`, even when the component depends back on
//! its consumer.

use std::collections::HashSet;

use super::*;
use crate::layout::DepRef;
use crate::registry::ComponentRegistry;
use crate::test_support::{component, test_component};

/// Takes `#[qualifier = "absent"] Option<Arc<Partner>>`.
struct Owner {
    partner: Option<Arc<Partner>>,
}

/// Takes `Arc<Owner>`.
struct Partner {
    owner: Arc<Owner>,
}

test_component!(Owner, "owner");
test_component!(Partner, "partner");

fn owner_dependencies() -> Vec<DependencyDescriptor> {
    vec![DependencyDescriptor {
        optional: true,
        qualifier: Some("absent"),
        ..dependency::<Partner>(false)
    }]
}

fn partner_dependencies() -> Vec<DependencyDescriptor> {
    vec![dependency::<Owner>(false)]
}

fn construct_owner(
    cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async move {
        let partner = cx.dep::<Arc<Partner>>(0, Some("absent")).await?;

        Ok(boxed_component("Owner", Arc::new(Owner { partner })))
    })
}

fn construct_partner(
    cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async move {
        let owner = cx
            .dep::<Arc<Owner>>(0, None)
            .await?
            .ok_or(Error::MissingComponent("Owner"))?;

        Ok(boxed_component("Partner", Arc::new(Partner { owner })))
    })
}

fn owner_descriptor() -> ComponentDescriptor {
    fn factories() -> &'static [ComponentFactoryDescriptor] {
        const {
            &[ComponentFactoryDescriptor {
                id: "owner",
                construct: construct_owner,
                construct_ready: None,
                dependencies: owner_dependencies,
                role: ComponentFactoryRole::Explicit,
                scopes: &[],
            }]
        }
    }

    component::<Owner>("owner", factories).with_scope(TestScope::KEY)
}

fn partner_descriptor() -> ComponentDescriptor {
    fn factories() -> &'static [ComponentFactoryDescriptor] {
        const {
            &[ComponentFactoryDescriptor {
                id: "partner",
                construct: construct_partner,
                construct_ready: None,
                dependencies: partner_dependencies,
                role: ComponentFactoryRole::Explicit,
                scopes: &[],
            }]
        }
    }

    component::<Partner>("partner", factories).with_scope(TestScope::KEY)
}

#[tokio::test]
async fn an_optional_qualified_edge_no_provider_names_is_planned_absent_and_resolves_to_none() {
    let components = [partner_descriptor(), owner_descriptor()];
    let registry = ComponentRegistry {
        components: components.to_vec(),
        providers: Vec::new(),
    };

    registry
        .validate_dependencies(&components)
        .expect("an optional qualified edge naming no provider validates");

    let selection = registry
        .provider_selection_model(&components)
        .expect("the components select no providers");
    let order: Vec<ComponentDescriptor> =
        super::order::topological_sort(&components, &HashSet::new(), &selection, |_, _| true)
            .expect("the qualified edge imposes no wait, so there is no cycle")
            .into_iter()
            .copied()
            .collect();
    let layout = Arc::new(
        crate::SlotLayout::plan(
            TestScope::KEY,
            &[],
            &order,
            &HashMap::new(),
            &selection,
            |_, _| true,
        )
        .expect("the scope plans"),
    );
    let owner_slot = layout
        .slot_of(TypeId::of::<Owner>())
        .expect("the owner has a slot");

    assert!(
        matches!(
            layout.spec(owner_slot).dependencies[0].source,
            DepRef::Absent
        ),
        "the qualified edge is planned absent, got {:?}",
        layout.spec(owner_slot).dependencies[0].source
    );

    let scope_registry = ScopeRegistry::from_selection_model(
        HashMap::new(),
        components
            .iter()
            .map(|component| (component.ty.type_id, *component))
            .collect(),
        Arc::new(selection),
    )
    .expect("the registry validates");
    let scope = ScopeContainer::open_planned(
        root().await,
        Arc::new(scope_registry),
        &layout,
        None,
        Vec::new(),
        Arc::new(()),
    )
    .await
    .expect("the scope opens");

    let owner = scope.get::<Owner>().expect("the owner is built");
    let partner = scope.get::<Partner>().expect("the partner is built");

    assert!(
        owner.partner.is_none(),
        "the qualified edge resolves to `None`"
    );
    assert!(Arc::ptr_eq(&partner.owner, &owner));
}
