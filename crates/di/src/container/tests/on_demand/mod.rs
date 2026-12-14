//! Entry plans and the slots an opening leaves out, built on demand.

use super::*;
use crate::test_support::{component, test_component};
use crate::{FromContainer, UnplannedConstruction, dispatch_factory, factory_dependencies};

/// Builds counted so far, per component.
static LEAVES: AtomicUsize = AtomicUsize::new(0);
static BRANCHES: AtomicUsize = AtomicUsize::new(0);
static OTHERS: AtomicUsize = AtomicUsize::new(0);

/// A component without dependencies.
struct Leaf;

/// A component depending on [`Leaf`] in the same scope.
struct Branch {
    leaf: Arc<Leaf>,
}

/// A component no entry targets.
struct Other;

test_component!(Leaf, "leaf");
test_component!(Branch, "branch");
test_component!(Other, "other");

async fn leaf() -> Leaf {
    LEAVES.fetch_add(1, Ordering::SeqCst);

    Leaf
}

async fn branch(leaf: Arc<Leaf>) -> Branch {
    BRANCHES.fetch_add(1, Ordering::SeqCst);

    Branch { leaf }
}

async fn other() -> Other {
    OTHERS.fetch_add(1, Ordering::SeqCst);

    Other
}

/// Declares a `TestScope` component descriptor function `$name` built by factory `$factory`,
/// declaring the factory's parameters as its dependencies, or those `$dependencies` lists.
macro_rules! scoped {
    ($name:ident, $ty:ty, $id:literal, $factory:ident) => {
        scoped!($name, $ty, $id, $factory, || factory_dependencies($factory));
    };
    ($name:ident, $ty:ty, $id:literal, $factory:ident, $dependencies:expr) => {
        fn $name() -> ComponentDescriptor {
            fn factories() -> &'static [ComponentFactoryDescriptor] {
                const {
                    &[ComponentFactoryDescriptor {
                        id: $id,
                        construct: |cx| dispatch_factory($factory, cx),
                        construct_ready: None,
                        dependencies: $dependencies,
                        role: ComponentFactoryRole::Explicit,
                        scopes: &[],
                    }]
                }
            }

            let mut descriptor = component::<$ty>($id, factories);

            descriptor.scope = TestScope::KEY;

            descriptor
        }
    };
}

scoped!(leaf_descriptor, Leaf, "leaf", leaf);
scoped!(branch_descriptor, Branch, "branch", branch);
scoped!(other_descriptor, Other, "other", other);

fn layout() -> Arc<crate::SlotLayout> {
    Arc::new(plan(&[
        leaf_descriptor(),
        branch_descriptor(),
        other_descriptor(),
    ]))
}

async fn open(
    layout: &Arc<crate::SlotLayout>,
    plan: Option<&crate::EntryPlan>,
) -> Arc<ScopeContainer> {
    open_under(root().await, registry(), layout, plan)
        .await
        .expect("the scope opens")
}

/// Opens `layout` under `parent` with `plan`, seeding nothing.
async fn open_under(
    parent: Arc<ScopeContainer>,
    registry: Arc<ScopeRegistry>,
    layout: &Arc<crate::SlotLayout>,
    plan: Option<&crate::EntryPlan>,
) -> crate::Result<Arc<ScopeContainer>> {
    ScopeContainer::open_planned(parent, registry, layout, plan, Vec::new(), Arc::new(())).await
}

/// The plan of an entry injecting `targets` into `layout`, whose components select no
/// providers.
fn entry_plan(layout: &crate::SlotLayout, targets: &[DependencyDescriptor]) -> crate::EntryPlan {
    entry_plan_under(layout, targets, UnplannedConstruction::Allow)
}

/// As [`entry_plan`], under the `unplanned` construction policy.
fn entry_plan_under(
    layout: &crate::SlotLayout,
    targets: &[DependencyDescriptor],
    unplanned: UnplannedConstruction,
) -> crate::EntryPlan {
    let selection = crate::registry::ProviderSelectionModel::new(&[], Vec::new(), HashMap::new())
        .expect("an empty selection model validates");

    layout.plan_entry(targets, &selection, |_, _| true, unplanned)
}

/// A scope of `components` whose opening built none of them.
async fn unbuilt(components: &[ComponentDescriptor]) -> Arc<ScopeContainer> {
    let layout = Arc::new(plan(components));

    open(&layout, Some(&entry_plan(&layout, &[]))).await
}

/// The layout of a [`SameNameScope`] of `components` opened under the [`TestScope`] that
/// `parent_layout` plans with `parent_components`.
fn child_layout(
    parent_layout: &Arc<crate::SlotLayout>,
    parent_components: &[ComponentDescriptor],
    components: &[ComponentDescriptor],
) -> Arc<crate::SlotLayout> {
    let effective = [parent_components, components].concat();
    let selection =
        crate::registry::ProviderSelectionModel::new(&effective, Vec::new(), HashMap::new())
            .expect("the components select no providers");

    Arc::new(
        crate::SlotLayout::plan(
            SameNameScope::KEY,
            &[],
            components,
            &HashMap::from([(TestScope::ID, Arc::clone(parent_layout))]),
            &selection,
            |_, _| true,
        )
        .expect("the child scope plans"),
    )
}

/// Resolves `H` from `scope` on a task of its own.
fn resolving<H: crate::Injectable + Send>(
    scope: &Arc<ScopeContainer>,
) -> tokio::task::JoinHandle<crate::Result<Option<H>>> {
    let scope = Arc::clone(scope);

    tokio::spawn(async move { scope.resolve::<H>().await })
}

fn builds() -> [usize; 3] {
    [&LEAVES, &BRANCHES, &OTHERS].map(|count| count.load(Ordering::SeqCst))
}

#[tokio::test]
async fn an_entry_builds_its_targets_and_their_local_dependencies_only() {
    let layout = layout();
    let plan = entry_plan(&layout, &[<Arc<Branch> as FromContainer>::dependency()]);

    let scope = open(&layout, Some(&plan)).await;

    assert_eq!(plan.len(), 2, "the branch and the leaf it depends on");
    assert_eq!(builds(), [1, 1, 0]);
    assert!(
        scope.get::<Other>().is_none(),
        "a synchronous read sees only what the opening built"
    );
}

#[tokio::test]
async fn a_left_out_slot_is_built_once_on_demand() {
    let layout = layout();
    let plan = entry_plan(&layout, &[]);
    let scope = open(&layout, Some(&plan)).await;

    let resolutions = (0..8).map(|_| {
        let scope = Arc::clone(&scope);

        tokio::spawn(async move {
            scope
                .resolve::<Arc<Branch>>()
                .await
                .expect("resolution succeeds")
                .expect("the branch is built on demand")
        })
    });
    let branches = futures::future::join_all(resolutions).await;
    let first = branches[0].as_ref().expect("the resolution task finishes");

    assert!(plan.is_empty());
    assert_eq!(builds(), [1, 1, 0], "each slot is built once");
    assert!(branches.iter().all(|branch| {
        Arc::ptr_eq(
            branch.as_ref().expect("the resolution task finishes"),
            first,
        )
    }));
    assert!(Arc::ptr_eq(
        &first.leaf,
        &scope
            .get::<Leaf>()
            .expect("the leaf was built with its branch")
    ));
}

#[tokio::test]
async fn an_extraction_builds_the_slot_it_needs() {
    let layout = layout();
    let plan = entry_plan(&layout, &[]);
    let scope = open(&layout, Some(&plan)).await;

    let other = scope
        .extract::<Option<Arc<Other>>>()
        .await
        .expect("extraction succeeds");

    assert!(other.is_some());
    assert_eq!(builds(), [0, 0, 1]);
}

/// A component whose construction awaits a [`Leaf`] it reaches lazily.
struct Eager {
    leaf: Arc<Leaf>,
}

test_component!(Eager, "eager");

fn construct_eager(
    cx: &mut ComponentConstructionContext,
) -> Pin<Box<dyn Future<Output = crate::Result<BoxedComponent>> + Send + '_>> {
    Box::pin(async move {
        let lazy = <crate::Lazy<Arc<Leaf>> as FromContainer>::from_container(cx).await?;
        let leaf = lazy.get_or_create().await?;

        Ok(boxed_component("Eager", Arc::new(Eager { leaf })))
    })
}

fn eager_descriptor() -> ComponentDescriptor {
    fn factories() -> &'static [ComponentFactoryDescriptor] {
        const {
            &[ComponentFactoryDescriptor {
                id: "eager",
                construct: construct_eager,
                construct_ready: None,
                dependencies: no_dependencies,
                role: ComponentFactoryRole::Explicit,
                scopes: &[],
            }]
        }
    }

    let mut descriptor = component::<Eager>("eager", factories);

    descriptor.scope = TestScope::KEY;

    descriptor
}

#[tokio::test]
async fn a_slot_built_on_demand_can_build_another_while_it_runs() {
    let layout = Arc::new(plan(&[eager_descriptor(), leaf_descriptor()]));
    let plan = entry_plan(&layout, &[]);
    let scope = open(&layout, Some(&plan)).await;

    let eager = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        scope.resolve::<Arc<Eager>>(),
    )
    .await
    .expect("building a slot from inside another on-demand build does not deadlock")
    .expect("resolution succeeds")
    .expect("the component is built on demand");

    assert!(Arc::ptr_eq(
        &eager.leaf,
        &scope.get::<Leaf>().expect("the leaf was built on demand")
    ));
}

#[tokio::test]
async fn a_child_builds_the_parent_slots_its_planned_factories_read() {
    let parent_layout = layout();
    let mut child_branch = branch_descriptor();

    child_branch.scope = SameNameScope::KEY;

    let child_layout = child_layout(&parent_layout, &[leaf_descriptor()], &[child_branch]);
    let parent = open(&parent_layout, Some(&entry_plan(&parent_layout, &[]))).await;

    let child = open_under(Arc::clone(&parent), registry(), &child_layout, None)
        .await
        .expect("the child opens and builds the parent slot its branch reads");

    assert_eq!(builds(), [1, 1, 0]);
    assert!(Arc::ptr_eq(
        &child
            .get::<Branch>()
            .expect("the child built its branch")
            .leaf,
        &parent
            .get::<Leaf>()
            .expect("the parent built its leaf for the child")
    ));
}

mod cycles;
mod declared;
mod deferred;
mod deferred_building;
mod eager;
mod extract;
mod fresh;
mod open_scopes;
mod providers;
mod seeds;
mod transient_cycles;
mod transients;
