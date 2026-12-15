//! Factories that wait for a component they resolve from an open scope they hold.

use std::sync::OnceLock;

use super::cycles::cycle_resolving;
use super::*;
use crate::Lazy;

/// An open scope, set once it is open, for a factory that resolves from it directly.
struct OpenScope(OnceLock<Weak<ScopeContainer>>);

impl OpenScope {
    const fn new() -> Self {
        Self(OnceLock::new())
    }

    fn hold(&self, scope: &Arc<ScopeContainer>) {
        self.0
            .set(Arc::downgrade(scope))
            .expect("one test holds one scope");
    }

    async fn resolve<H: Injectable>(&self) -> crate::Result<Option<H>> {
        let scope = self
            .0
            .get()
            .and_then(Weak::upgrade)
            .expect("the scope is open");

        scope.resolve::<H>().await
    }
}

static HOUSE: OpenScope = OpenScope::new();

/// A component whose factory resolves [`Tenant`] from its own scope, [`HOUSE`].
struct Landlord;

/// A component depending on [`Landlord`] directly.
struct Tenant;

test_component!(Landlord, "landlord");
test_component!(Tenant, "tenant");

async fn landlord() -> crate::Result<Landlord> {
    HOUSE.resolve::<Arc<Tenant>>().await?;

    Ok(Landlord)
}

async fn tenant(_landlord: Arc<Landlord>) -> Tenant {
    Tenant
}

scoped!(landlord_descriptor, Landlord, "landlord", landlord);
scoped!(tenant_descriptor, Tenant, "tenant", tenant);

#[tokio::test]
async fn a_factory_resolving_a_component_that_needs_it_from_its_scope_fails() {
    let scope = unbuilt(&[landlord_descriptor(), tenant_descriptor()]).await;

    HOUSE.hold(&scope);

    let expected = ["landlord", "tenant"];

    assert_eq!(cycle_resolving::<Landlord>(&scope).await, expected);
    assert_eq!(cycle_resolving::<Tenant>(&scope).await, expected);
}

static PLATFORM: OpenScope = OpenScope::new();

/// A component of the parent scope whose factory resolves [`Train`] from the child scope
/// [`PLATFORM`].
struct Station;

/// A component of the child scope whose factory awaits [`Station`].
struct Train;

test_component!(Station, "station");
test_component!(Train, "train");

async fn station() -> crate::Result<Station> {
    PLATFORM.resolve::<Arc<Train>>().await?;

    Ok(Station)
}

async fn train(station: Lazy<Arc<Station>>) -> crate::Result<Train> {
    station.get_or_create().await?;

    Ok(Train)
}

scoped!(station_descriptor, Station, "station", station);
scoped!(train_descriptor, Train, "train", train);

#[tokio::test]
async fn a_cycle_crossing_a_parent_and_a_child_scope_fails_from_either_side() {
    let train = ComponentDescriptor {
        scope: SameNameScope::KEY,
        ..train_descriptor()
    };
    let stations = [station_descriptor()];
    let parent_layout = Arc::new(plan(&stations));
    let child_layout = child_layout(&parent_layout, &stations, &[train]);
    let parent = open(&parent_layout, Some(&entry_plan(&parent_layout, &[]))).await;
    let child = open_under(
        Arc::clone(&parent),
        registry(),
        &child_layout,
        Some(&entry_plan(&child_layout, &[])),
    )
    .await
    .expect("the child opens");

    PLATFORM.hold(&child);

    assert_eq!(
        cycle_resolving::<Station>(&parent).await,
        ["train", "station"]
    );
    assert_eq!(cycle_resolving::<Train>(&child).await, ["station", "train"]);
}
