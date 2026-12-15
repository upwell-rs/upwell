//! What reads and resolutions see of a deferred cycle while it is being built on demand.

use super::*;
use crate::Deferred;

/// Holds a factory until the test releases it, telling the test when the factory started.
struct Gate {
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

impl Gate {
    const fn new() -> Self {
        Self {
            started: tokio::sync::Notify::const_new(),
            release: tokio::sync::Notify::const_new(),
        }
    }

    async fn pass(&self) {
        self.started.notify_one();
        self.release.notified().await;
    }
}

/// Declares a deferred cycle of `$first`, reaching `$second` once its scope hydrates it, and
/// `$second`, depending on `$first` directly and built once the static `$gate` releases it.
/// Each component is given as its type, its identity, its factory, which also names the field the
/// other one holds it in, and its descriptor function.
macro_rules! gated_cycle {
    (
        $first:ident, $first_id:literal, $first_factory:ident, $first_descriptor:ident;
        $second:ident, $second_id:literal, $second_factory:ident, $second_descriptor:ident;
        $gate:ident
    ) => {
        static $gate: Gate = Gate::new();

        #[doc = concat!("Half of a cycle, deferring to [`", stringify!($second), "`].")]
        struct $first {
            $second_factory: Deferred<$second>,
        }

        #[doc = concat!("The other half of the cycle, held by [`", stringify!($gate), "`].")]
        struct $second {
            $first_factory: Arc<$first>,
        }

        test_component!($first, $first_id);
        test_component!($second, $second_id);

        async fn $first_factory($second_factory: Deferred<$second>) -> $first {
            $first { $second_factory }
        }

        async fn $second_factory($first_factory: Arc<$first>) -> $second {
            $gate.pass().await;

            $second { $first_factory }
        }

        scoped!($first_descriptor, $first, $first_id, $first_factory);
        scoped!($second_descriptor, $second, $second_id, $second_factory);
    };
}

gated_cycle!(
    Hub, "hub", hub, hub_descriptor;
    Spoke, "spoke", spoke, spoke_descriptor;
    SPOKE_GATE
);

static RIM_GATE: Gate = Gate::new();

/// A slot after the cycle that only some resolutions build, held by [`RIM_GATE`].
struct Rim {
    _hub: Arc<Hub>,
}

test_component!(Rim, "rim");

async fn rim(hub: Arc<Hub>) -> Rim {
    RIM_GATE.pass().await;

    Rim { _hub: hub }
}

scoped!(rim_descriptor, Rim, "rim", rim);

#[tokio::test]
async fn a_cycle_member_returned_while_another_group_still_builds_reads_its_other_half() {
    let scope = unbuilt(&[hub_descriptor(), spoke_descriptor(), rim_descriptor()]).await;
    let building = resolving::<Arc<Rim>>(&scope);

    SPOKE_GATE.started.notified().await;

    let reading = resolving::<Arc<Hub>>(&scope);

    SPOKE_GATE.release.notify_one();
    RIM_GATE.started.notified().await;

    let hub = reading
        .await
        .expect("the reading task finishes")
        .expect("the hub resolves")
        .expect("the hub is built");
    let spoke = scope.get::<Spoke>().expect("the spoke is built");
    let read = hub.spoke.try_get();

    RIM_GATE.release.notify_one();

    let built = building.await.expect("the building task finishes");

    assert!(
        read.is_some_and(|read| Arc::ptr_eq(&read, &spoke)),
        "the hub reads its spoke before the group that built them hydrates it"
    );
    assert!(Arc::ptr_eq(&spoke.hub, &hub));
    assert!(built.is_ok_and(|built| built.is_some()));
}

gated_cycle!(
    Axle, "axle", axle, axle_descriptor;
    Wheel, "wheel", wheel, wheel_descriptor;
    WHEEL_GATE
);

/// Whether `axle` reaches its wheel through its deferred dependency as soon as it is returned.
fn reaches_its_wheel(axle: &crate::Result<Option<Arc<Axle>>>) -> bool {
    axle.as_ref().is_ok_and(|axle| {
        axle.as_ref()
            .is_some_and(|axle| axle.wheel.try_get().is_some())
    })
}

#[tokio::test]
async fn a_cycle_member_built_while_its_group_still_builds_the_other_half_waits_for_it() {
    let scope = unbuilt(&[axle_descriptor(), wheel_descriptor()]).await;
    let building = resolving::<Arc<Axle>>(&scope);

    WHEEL_GATE.started.notified().await;

    let built_half = scope.get::<Axle>();
    let (resolved_reaches, extracted_reaches, ()) = tokio::join!(
        async { reaches_its_wheel(&scope.resolve::<Arc<Axle>>().await) },
        async { reaches_its_wheel(&scope.extract::<Arc<Axle>>().await.map(Some)) },
        async { WHEEL_GATE.release.notify_one() },
    );
    let built = building.await.expect("the building task finishes");

    assert!(built_half.is_some(), "the axle is built before its wheel");
    assert!(
        resolved_reaches,
        "a resolution returns the axle only once its wheel is built"
    );
    assert!(
        extracted_reaches,
        "an extraction returns the axle only once its wheel is built"
    );
    assert!(built.is_ok_and(|built| built.is_some()));

    let axle = scope.get::<Axle>().expect("the axle is built");
    let wheel = scope.get::<Wheel>().expect("the wheel is built");

    assert!(Arc::ptr_eq(&wheel.axle, &axle));
}

gated_cycle!(
    Door, "door", door, door_descriptor;
    Frame, "frame", frame, frame_descriptor;
    FRAME_GATE
);

#[tokio::test]
async fn a_synchronous_read_during_a_cycles_construction_returns_the_half_built_so_far() {
    let scope = unbuilt(&[door_descriptor(), frame_descriptor()]).await;
    let building = resolving::<Arc<Door>>(&scope);

    FRAME_GATE.started.notified().await;

    let door = scope.get::<Door>().expect("the door is built already");
    let frame = scope.get::<Frame>();
    let early = door.frame.try_get();
    let panicked = tokio::spawn({
        let door = Arc::clone(&door);

        async move { door.frame.get() }
    })
    .await
    .err()
    .expect("reading the missing half panics");

    FRAME_GATE.release.notify_one();

    let resolved = building
        .await
        .expect("the building task finishes")
        .expect("the cycle builds")
        .expect("the door is built");
    let message = panicked
        .into_panic()
        .downcast::<String>()
        .expect("the panic carries a message");

    assert!(frame.is_none(), "the frame is still being built");
    assert!(early.is_none(), "the door cannot reach its frame yet");
    assert!(message.contains(std::any::type_name::<Frame>()));
    assert!(Arc::ptr_eq(&resolved, &door));
    assert!(Arc::ptr_eq(&door.frame.get().door, &door));
}
