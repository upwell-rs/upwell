//! Factories that run again inside their own run, as a transient component and a
//! [`Fresh`] rebuild are built anew for every request.

use super::cycles::{Latch, cycle_resolving, finishes};
use super::*;
use crate::{Fresh, Lazy};

/// Declares the component `$ty` whose factory awaits the `$handle` of `$target` with
/// `$method`, and its descriptor function `$descriptor`.
macro_rules! awaiting {
    ($ty:ident, $id:literal, $factory:ident, $descriptor:ident, $handle:ident<$target:ident>, $method:ident) => {
        #[doc = concat!("A component awaiting [`", stringify!($target), "`].")]
        struct $ty;

        test_component!($ty, $id);

        async fn $factory(target: $handle<Arc<$target>>) -> crate::Result<$ty> {
            target.$method().await?;

            Ok($ty)
        }

        scoped!($descriptor, $ty, $id, $factory);
    };
}

/// A scope of `components`, none built, in a registry that also builds `transients`.
async fn scope_with(
    transients: &[ComponentDescriptor],
    components: &[ComponentDescriptor],
) -> Arc<ScopeContainer> {
    let transients = transients
        .iter()
        .map(|component| ComponentDescriptor {
            scope: Transient::KEY,
            ..*component
        })
        .collect::<Vec<_>>();
    let effective = [transients.as_slice(), components].concat();
    let selection = Arc::new(
        crate::registry::ProviderSelectionModel::new(&effective, Vec::new(), HashMap::new())
            .expect("the components select no providers"),
    );
    let registry = ScopeRegistry::from_placements(
        transients
            .iter()
            .map(|component| (component.ty.type_id, *component))
            .collect(),
        &effective,
        Arc::clone(&selection),
    )
    .expect("the registry validates");
    let layout = Arc::new(
        crate::SlotLayout::plan(
            TestScope::KEY,
            &[],
            components,
            &HashMap::new(),
            &selection,
            |_, _| true,
        )
        .expect("the scope plans"),
    );

    open_under(
        root().await,
        Arc::new(registry),
        &layout,
        Some(&entry_plan(&layout, &[])),
    )
    .await
    .expect("the scope opens")
}

awaiting!(Own, "own", own, own_descriptor, Lazy<Own>, get_or_create);
awaiting!(Again, "again", again, again_descriptor, Lazy<Again>, create);

#[tokio::test]
async fn a_transient_awaiting_itself_fails() {
    let scope = scope_with(&[own_descriptor()], &[]).await;

    assert_eq!(cycle_resolving::<Own>(&scope).await, ["own"]);
}

#[tokio::test]
async fn a_transient_creating_itself_fails() {
    let scope = scope_with(&[again_descriptor()], &[]).await;

    assert_eq!(cycle_resolving::<Again>(&scope).await, ["again"]);
}

awaiting!(
    Ping,
    "ping",
    ping,
    ping_descriptor,
    Lazy<Pong>,
    get_or_create
);
awaiting!(
    Pong,
    "pong",
    pong,
    pong_descriptor,
    Lazy<Ping>,
    get_or_create
);
awaiting!(Tick, "tick", tick, tick_descriptor, Lazy<Tock>, create);
awaiting!(Tock, "tock", tock, tock_descriptor, Lazy<Tick>, create);

#[tokio::test]
async fn transients_awaiting_each_other_fail() {
    let scope = scope_with(&[ping_descriptor(), pong_descriptor()], &[]).await;
    let mut components = cycle_resolving::<Ping>(&scope).await;

    components.sort_unstable();

    assert_eq!(components, ["ping", "pong"]);
}

#[tokio::test]
async fn transients_creating_each_other_fail() {
    let scope = scope_with(&[tick_descriptor(), tock_descriptor()], &[]).await;
    let mut components = cycle_resolving::<Tick>(&scope).await;

    components.sort_unstable();

    assert_eq!(components, ["tick", "tock"]);
}

awaiting!(Dawn, "dawn", dawn, dawn_descriptor, Lazy<Noon>, create);
awaiting!(
    Noon,
    "noon",
    noon,
    noon_descriptor,
    Lazy<Dusk>,
    get_or_create
);
awaiting!(Dusk, "dusk", dusk, dusk_descriptor, Fresh<Dawn>, create);

#[tokio::test]
async fn a_cycle_of_transients_is_named_in_the_order_they_ask_for_each_other() {
    let transients = [dawn_descriptor(), noon_descriptor(), dusk_descriptor()];
    let scope = scope_with(&transients, &[]).await;
    let mut components = cycle_resolving::<Dawn>(&scope).await;
    let dawn = components
        .iter()
        .position(|component| *component == "dawn")
        .expect("the cycle names the dawn");

    components.rotate_left(dawn);

    assert_eq!(components, ["dawn", "noon", "dusk"]);
}

/// A scoped component depending on the transient [`Own`] directly.
struct Owner;

test_component!(Owner, "owner");

async fn owner(_own: Arc<Own>) -> Owner {
    Owner
}

scoped!(owner_descriptor, Owner, "owner", owner);

#[tokio::test]
async fn a_component_depending_on_a_transient_awaiting_itself_fails() {
    let scope = scope_with(&[own_descriptor()], &[owner_descriptor()]).await;

    assert_eq!(cycle_resolving::<Owner>(&scope).await, ["own"]);
}

awaiting!(Anew, "anew", anew, anew_descriptor, Fresh<Anew>, create);

#[tokio::test]
async fn a_transient_rebuilding_itself_fails() {
    let scope = scope_with(&[anew_descriptor()], &[]).await;

    assert_eq!(cycle_resolving::<Anew>(&scope).await, ["anew"]);
}

#[tokio::test]
async fn a_scoped_component_rebuilding_itself_fails() {
    let scope = scope_with(&[], &[anew_descriptor()]).await;

    assert_eq!(cycle_resolving::<Anew>(&scope).await, ["anew"]);
}

/// A transient whose factory awaits itself twice at once.
struct Fork;

test_component!(Fork, "fork");

async fn fork(left: Lazy<Arc<Fork>>, right: Lazy<Arc<Fork>>) -> crate::Result<Fork> {
    let (left, right) = tokio::join!(left.create(), right.create());

    left.and(right)?;

    Ok(Fork)
}

scoped!(fork_descriptor, Fork, "fork", fork);

#[tokio::test]
async fn a_transient_awaiting_itself_twice_at_once_fails() {
    let scope = scope_with(&[fork_descriptor()], &[]).await;

    assert_eq!(cycle_resolving::<Fork>(&scope).await, ["fork"]);
}

awaiting!(
    Anchor,
    "anchor",
    anchor,
    anchor_descriptor,
    Lazy<Rope>,
    get_or_create
);
awaiting!(Rope, "rope", rope, rope_descriptor, Lazy<Anchor>, create);

awaiting!(Keel, "keel", keel, keel_descriptor, Lazy<Sail>, create);
awaiting!(Sail, "sail", sail, sail_descriptor, Lazy<Keel>, create);

#[tokio::test]
async fn a_cycle_through_a_scoped_component_and_a_transient_names_both() {
    let scope = scope_with(
        &[rope_descriptor(), sail_descriptor()],
        &[anchor_descriptor(), keel_descriptor()],
    )
    .await;

    assert_eq!(cycle_resolving::<Anchor>(&scope).await, ["rope", "anchor"]);
    assert_eq!(cycle_resolving::<Rope>(&scope).await, ["rope", "anchor"]);
    assert_eq!(cycle_resolving::<Keel>(&scope).await, ["sail", "keel"]);
    assert_eq!(cycle_resolving::<Sail>(&scope).await, ["sail", "keel"]);
}

/// How many times [`Retry`]'s factory has run.
static ATTEMPTS: AtomicUsize = AtomicUsize::new(0);

/// A transient whose factory asks for itself again on its first three runs.
struct Retry {
    inner: Option<Arc<Retry>>,
}

test_component!(Retry, "retry");

async fn retry(again: Lazy<Arc<Retry>>) -> crate::Result<Retry> {
    let inner = if ATTEMPTS.fetch_add(1, Ordering::SeqCst) < 3 {
        Some(again.get_or_create().await?)
    } else {
        None
    };

    Ok(Retry { inner })
}

scoped!(retry_descriptor, Retry, "retry", retry);

#[tokio::test]
async fn a_transient_that_stops_asking_for_itself_is_built() {
    let scope = scope_with(&[retry_descriptor()], &[]).await;

    let retry = finishes(scope.resolve::<Arc<Retry>>())
        .await
        .expect("the retries end")
        .expect("the transient is built");
    let nested = std::iter::successors(retry.inner.as_ref(), |retry| retry.inner.as_ref()).count();

    assert_eq!(nested, 3);
}

static PEERS: AtomicUsize = AtomicUsize::new(0);
static PEERS_MET: Latch = Latch::new();

/// A transient built only while two others of its kind are being built.
struct Peer;

test_component!(Peer, "peer");

async fn peer() -> Peer {
    if PEERS.fetch_add(1, Ordering::SeqCst) == 2 {
        PEERS_MET.set();
    }

    PEERS_MET.wait().await;

    Peer
}

scoped!(peer_descriptor, Peer, "peer", peer);

#[tokio::test]
async fn concurrent_builds_of_one_transient_succeed() {
    let scope = scope_with(&[peer_descriptor()], &[]).await;
    let elsewhere = tokio::spawn({
        let scope = Arc::clone(&scope);

        async move { finishes(scope.resolve::<Arc<Peer>>()).await }
    });

    let (first, second) = finishes(async {
        tokio::join!(scope.resolve::<Arc<Peer>>(), scope.resolve::<Arc<Peer>>())
    })
    .await;
    let third = elsewhere.await.expect("the other task finishes");

    for peer in [first, second, third] {
        assert!(peer.expect("the transient resolves").is_some());
    }
}
