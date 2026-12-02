//! Transients built while a slot an opening left out is built on demand.

use upwell_core::TypeDescriptor;

use super::seeds::{Stamp, stamp_descriptor};
use super::*;
use crate::Dynamic;
use crate::test_support::no_dependencies;

/// A transient reading the [`Stamp`] seeded into whichever scope requests it, over a
/// runtime-provided edge scope validation exempts.
struct Keyring {
    stamp: Dynamic<Stamp>,
}

/// A scoped component reading [`Keyring`] through a planned transient edge.
struct Holder {
    keyring: Arc<Keyring>,
}

/// A scoped component resolving [`Keyring`] by type, through no planned edge.
struct UnplannedHolder {
    keyring: Arc<Keyring>,
}

test_component!(Keyring, "keyring");
test_component!(Holder, "holder");
test_component!(UnplannedHolder, "unplanned-holder");

fn keyring_dependencies() -> Vec<DependencyDescriptor> {
    vec![dependency::<Stamp>(true)]
}

fn construct_keyring(
    cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async move {
        let stamp = cx
            .dep::<Stamp>(0, None)
            .await?
            .ok_or(Error::MissingComponent("Stamp"))?;

        Ok(boxed_component(
            "Keyring",
            Arc::new(Keyring {
                stamp: Dynamic(stamp),
            }),
        ))
    })
}

fn construct_unplanned_holder(
    cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async move {
        let keyring = cx
            .resolve::<Arc<Keyring>>()
            .await?
            .ok_or(Error::MissingComponent("Keyring"))?;

        Ok(boxed_component(
            "UnplannedHolder",
            Arc::new(UnplannedHolder { keyring }),
        ))
    })
}

async fn holder(keyring: Arc<Keyring>) -> Holder {
    Holder { keyring }
}

fn keyring_descriptor() -> ComponentDescriptor {
    fn factories() -> &'static [ComponentFactoryDescriptor] {
        const {
            &[ComponentFactoryDescriptor {
                id: "keyring",
                construct: construct_keyring,
                construct_ready: None,
                dependencies: keyring_dependencies,
                role: ComponentFactoryRole::Explicit,
                scopes: &[],
            }]
        }
    }

    let mut descriptor = component::<Keyring>("keyring", factories);

    descriptor.scope = Transient::KEY;

    descriptor
}

fn unplanned_holder_descriptor() -> ComponentDescriptor {
    fn factories() -> &'static [ComponentFactoryDescriptor] {
        const {
            &[ComponentFactoryDescriptor {
                id: "unplanned-holder",
                construct: construct_unplanned_holder,
                construct_ready: None,
                dependencies: no_dependencies,
                role: ComponentFactoryRole::Explicit,
                scopes: &[],
            }]
        }
    }

    let mut descriptor = component::<UnplannedHolder>("unplanned-holder", factories);

    descriptor.scope = TestScope::KEY;

    descriptor
}

scoped!(holder_descriptor, Holder, "holder", holder);

/// Opens a `TestScope` seeded with `Stamp(7)` whose entry injects `targets`, with
/// [`Keyring`] registered as a transient. Every holder the entry does not reach is left out
/// and built on demand.
async fn open_seeded(targets: &[DependencyDescriptor]) -> Arc<ScopeContainer> {
    let keyring = keyring_descriptor();
    let order = [
        stamp_descriptor(),
        holder_descriptor(),
        unplanned_holder_descriptor(),
    ];
    let known = [std::slice::from_ref(&keyring), order.as_slice()].concat();
    let selection = Arc::new(
        crate::registry::ProviderSelectionModel::new(&known, Vec::new(), HashMap::new())
            .expect("the components select no providers"),
    );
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
    let registry = ScopeRegistry::from_selection_model(
        HashMap::from([(keyring.ty.type_id, keyring)]),
        order
            .iter()
            .map(|component| (component.ty.type_id, *component))
            .collect(),
        selection,
    )
    .expect("the registry validates");
    let seed = BoxedComponent::stored(
        TypeDescriptor::of::<Stamp>(std::any::type_name::<Stamp>()),
        Stamp(7),
    );

    ScopeContainer::open_planned(
        root().await,
        Arc::new(registry),
        &layout,
        Some(&entry_plan(&layout, targets)),
        vec![seed],
        Arc::new(()),
    )
    .await
    .expect("the scope opens")
}

#[tokio::test]
async fn a_transient_built_while_the_opening_builds_its_slot_reads_the_scope_seed() {
    let scope = open_seeded(&[<Arc<Holder> as FromContainer>::dependency()]).await;

    let holder = scope
        .get::<Holder>()
        .expect("the opening built the holder its entry injects");

    assert_eq!(*holder.keyring.stamp, Stamp(7));
}

#[tokio::test]
async fn a_transient_built_for_a_slot_built_on_demand_reads_the_scope_seed() {
    let scope = open_seeded(&[]).await;

    assert!(
        scope.get::<Holder>().is_none(),
        "the opening left the holder out"
    );

    let holder = scope
        .resolve::<Arc<Holder>>()
        .await
        .expect("the keyring reads the stamp seeded into the requesting scope")
        .expect("the holder is built on demand");

    assert_eq!(*holder.keyring.stamp, Stamp(7));
}

#[tokio::test]
async fn a_transient_resolved_by_type_for_a_slot_built_on_demand_reads_the_scope_seed() {
    let scope = open_seeded(&[]).await;

    let holder = scope
        .resolve::<Arc<UnplannedHolder>>()
        .await
        .expect("the keyring reads the stamp seeded into the requesting scope")
        .expect("the holder is built on demand");

    assert_eq!(*holder.keyring.stamp, Stamp(7));
}
