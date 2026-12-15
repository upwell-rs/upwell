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

/// The stack a thread has unless it asks for another size.
const THREAD_STACK: usize = 2 * 1024 * 1024;

/// The components, sorted, of the cycle resolving `T` fails with on a thread with
/// [`THREAD_STACK`], from a scope as [`scope_with`] opens it. A cycle that overflows that stack
/// aborts the whole test process.
fn cycle_on_a_thread<T: crate::Component<Handle = Arc<T>>>(
    transients: Vec<ComponentDescriptor>,
    components: Vec<ComponentDescriptor>,
) -> Vec<&'static str> {
    let resolving = move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("the runtime builds")
            .block_on(async {
                let scope = scope_with(&transients, &components).await;
                let mut cycle = cycle_resolving::<T>(&scope).await;

                cycle.sort_unstable();

                cycle
            })
    };

    std::thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(resolving)
        .expect("the thread starts")
        .join()
        .expect("the resolution fails without panicking")
}

awaiting!(Dew, "dew", dew, dew_descriptor, Fresh<Fog>, create);
awaiting!(Fog, "fog", fog, fog_descriptor, Fresh<Rain>, create);
awaiting!(Rain, "rain", rain, rain_descriptor, Fresh<Dew>, create);

#[test]
fn three_scoped_components_rebuilding_each_other_fail() {
    let components = vec![dew_descriptor(), fog_descriptor(), rain_descriptor()];

    assert_eq!(
        cycle_on_a_thread::<Dew>(Vec::new(), components),
        ["dew", "fog", "rain"]
    );
}

awaiting!(Ash, "ash", ash, ash_descriptor, Fresh<Elm>, create);
awaiting!(Elm, "elm", elm, elm_descriptor, Fresh<Fir>, create);
awaiting!(Fir, "fir", fir, fir_descriptor, Fresh<Oak>, create);
awaiting!(Oak, "oak", oak, oak_descriptor, Fresh<Yew>, create);
awaiting!(Yew, "yew", yew, yew_descriptor, Fresh<Ash>, create);

/// Five components, each rebuilding the next.
fn five_rebuilding() -> Vec<ComponentDescriptor> {
    vec![
        ash_descriptor(),
        elm_descriptor(),
        fir_descriptor(),
        oak_descriptor(),
        yew_descriptor(),
    ]
}

#[test]
fn five_scoped_components_rebuilding_each_other_fail() {
    assert_eq!(
        cycle_on_a_thread::<Ash>(Vec::new(), five_rebuilding()),
        ["ash", "elm", "fir", "oak", "yew"]
    );
}

#[test]
fn five_transients_rebuilding_each_other_fail() {
    assert_eq!(
        cycle_on_a_thread::<Ash>(five_rebuilding(), Vec::new()),
        ["ash", "elm", "fir", "oak", "yew"]
    );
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

/// How many more runs of [`Retry`]'s factory ask for it again.
static RETRIES: AtomicUsize = AtomicUsize::new(0);

/// A transient whose factory asks for itself again while [`RETRIES`] lasts.
struct Retry {
    inner: Option<Arc<Retry>>,
}

test_component!(Retry, "retry");

async fn retry(again: Lazy<Arc<Retry>>) -> crate::Result<Retry> {
    let retries = RETRIES.load(Ordering::SeqCst);
    let inner = if retries > 0 {
        RETRIES.store(retries - 1, Ordering::SeqCst);

        Some(again.get_or_create().await?)
    } else {
        None
    };

    Ok(Retry { inner })
}

scoped!(retry_descriptor, Retry, "retry", retry);

#[tokio::test]
async fn a_transient_may_be_built_inside_its_own_build_eight_times() {
    let scope = scope_with(&[retry_descriptor()], &[]).await;

    RETRIES.store(8, Ordering::SeqCst);

    let retry = finishes(scope.resolve::<Arc<Retry>>())
        .await
        .expect("the retries end")
        .expect("the transient is built");
    let nested = std::iter::successors(retry.inner.as_ref(), |retry| retry.inner.as_ref()).count();

    assert_eq!(nested, 8);

    RETRIES.store(9, Ordering::SeqCst);

    assert_eq!(cycle_resolving::<Retry>(&scope).await, ["retry"]);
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
    let elsewhere = resolving::<Arc<Peer>>(&scope);

    let (first, second) = finishes(async {
        tokio::join!(scope.resolve::<Arc<Peer>>(), scope.resolve::<Arc<Peer>>())
    })
    .await;
    let third = finishes(elsewhere).await.expect("the other task finishes");

    for peer in [first, second, third] {
        assert!(peer.expect("the transient resolves").is_some());
    }
}
