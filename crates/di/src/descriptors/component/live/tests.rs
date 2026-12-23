use std::sync::Arc;

use super::cell::race;
use super::*;
use crate::descriptors::component::Injectable;
use crate::test_support::measure;

fn fixed() -> (Arc<u32>, Live<u32>) {
    let value = Arc::new(7);

    (Arc::clone(&value), Live::fixed(value))
}

#[test]
fn a_fixed_slot_reads_its_instance_without_a_cell() {
    let (value, live) = fixed();

    assert!(Arc::ptr_eq(&live.snapshot(), &value));
    assert_eq!(*live.get(), 7);
    assert!(Arc::ptr_eq(&live.clone().snapshot(), &value));
    assert!(
        <Arc<u32> as Injectable>::live_cell(&live).is_none(),
        "no transition can republish a fixed slot"
    );
}

#[test]
fn a_dep_read_from_a_fixed_slot_gets_its_own_cell() {
    let (value, live) = fixed();

    let dep = <Dep<u32> as Injectable>::from_stored(&live);

    assert!(Arc::ptr_eq(&dep.snapshot(), &value));

    dep.replace(Arc::new(8));

    assert_eq!(*dep.get(), 8, "the handle's own cell takes the replacement");
    assert!(
        Arc::ptr_eq(&live.snapshot(), &value),
        "the stored slot keeps its instance"
    );
}

#[test]
fn a_swappable_slot_shares_its_cell() {
    let live = Live::new(Arc::new(7));

    let dep = <Dep<u32> as Injectable>::from_stored(&live);

    dep.replace(Arc::new(8));

    assert_eq!(*live.get(), 8);
    assert!(<Arc<u32> as Injectable>::live_cell(&live).is_some());
}

#[test]
fn an_alias_keeps_the_storage_kind_of_its_instance() {
    let (_, fixed) = fixed();
    let swappable = Live::new(Arc::new(7));

    assert!(
        <Arc<str> as Injectable>::live_cell(&fixed.with_value::<str>(Arc::from("fixed"))).is_none()
    );
    assert!(
        <Arc<str> as Injectable>::live_cell(&swappable.with_value::<str>(Arc::from("live")))
            .is_some()
    );
}

/// A root slot holding `7`, the instance it was built with, and a prepared rebind of its cell
/// to `8`.
fn root_with_pending_rebind() -> (Live<u32>, Arc<u32>, LiveRebind) {
    let built = Arc::new(7);
    let root = <Arc<u32> as Injectable>::into_stored(Arc::clone(&built));
    let held = <Arc<u32> as Injectable>::live_cell(&root).expect("a root slot has a cell");
    let next = LiveCell::of(&Live::new(Arc::new(8_u32)));
    let rebind = held
        .rebind_to(&next)
        .expect("both cells hold the same type");

    (root, built, rebind)
}

/// A root slot holding `7`, a consumer's `Dep` sharing its cell, and the cell's rebind to `8`.
fn rebound_root() -> (Live<u32>, Dep<u32>, Arc<u32>) {
    let (root, built, rebind) = root_with_pending_rebind();
    let consumer = <Dep<u32> as Injectable>::from_stored(&root);

    rebind.commit();

    (root, consumer, built)
}

#[test]
fn a_rebound_root_slot_keeps_its_own_instance() {
    let (root, consumer, built) = rebound_root();

    assert!(
        Arc::ptr_eq(&<Arc<u32> as Injectable>::from_stored(&root), &built),
        "reads through the displaced root stay on its generation"
    );
    assert_eq!(*consumer.get(), 8, "the consumer's Dep follows the rebind");
    assert_eq!(
        *<Dep<u32> as Injectable>::from_stored(&root).get(),
        8,
        "a Dep read from the root shares the rebound cell"
    );
}

#[test]
fn a_root_slot_follows_a_replace_until_a_transition_rebinds_it() {
    let root = <Arc<u32> as Injectable>::into_stored(Arc::new(7));
    let dep = <Dep<u32> as Injectable>::from_stored(&root);

    dep.replace(Arc::new(9));

    assert_eq!(*<Arc<u32> as Injectable>::from_stored(&root), 9);
}

/// A root slot holding `7`, replaced with `9` through a consumer's `Dep`, then rebound to `8`.
fn replaced_then_rebound_root() -> (Live<u32>, Dep<u32>, Arc<u32>) {
    let root = <Arc<u32> as Injectable>::into_stored(Arc::new(7));
    let consumer = <Dep<u32> as Injectable>::from_stored(&root);
    let replaced = Arc::new(9_u32);
    let held = <Arc<u32> as Injectable>::live_cell(&root).expect("a root slot has a cell");
    let next = LiveCell::of(&Live::new(Arc::new(8_u32)));

    consumer.replace(Arc::clone(&replaced));
    held.rebind_to(&next)
        .expect("both cells hold the same type")
        .commit();

    (root, consumer, replaced)
}

#[test]
fn a_rebound_root_keeps_the_instance_a_replace_left_in_its_cell() {
    let (root, consumer, replaced) = replaced_then_rebound_root();

    assert!(
        Arc::ptr_eq(&<Arc<u32> as Injectable>::from_stored(&root), &replaced),
        "the displaced root reads what its cell held when it was rebound"
    );
    assert_eq!(*consumer.get(), 8, "the consumer's Dep follows the rebind");
}

#[test]
fn a_rebound_root_releases_a_replaced_instance_with_the_root() {
    let (root, consumer, replaced) = replaced_then_rebound_root();
    let released = Arc::downgrade(&replaced);

    drop(replaced);
    drop(root);

    assert!(
        released.upgrade().is_none(),
        "the consumer's cell does not keep the replaced instance alive"
    );
    assert_eq!(*consumer.get(), 8);
}

#[test]
fn a_rebound_root_releases_its_instance_with_the_root() {
    let (root, consumer, built) = rebound_root();
    let released = Arc::downgrade(&built);

    drop(built);
    drop(root);

    assert!(
        released.upgrade().is_none(),
        "the consumer's cell does not keep the displaced instance alive"
    );
    assert_eq!(*consumer.get(), 8);
}

#[test]
fn a_root_slot_allocates_its_cell_only_for_a_dep() {
    let value = Arc::new(7_u32);

    let (root, stored) = measure(|| <Arc<u32> as Injectable>::into_stored(Arc::clone(&value)));
    let (_, read) = measure(|| <Arc<u32> as Injectable>::from_stored(&root));
    let (_, shared) = measure(|| <Dep<u32> as Injectable>::from_stored(&root));

    assert_eq!(
        stored.allocations, 1,
        "storing a singleton allocates only its slot"
    );
    assert_eq!(read.allocations, 0);
    assert_eq!(
        shared.allocations, 2,
        "the first Dep allocates the shared cell and its swappable instance"
    );
}

#[test]
fn a_replace_after_a_rebind_keeps_the_root_on_its_own_instance() {
    let (root, consumer, built) = rebound_root();

    consumer.replace(Arc::new(10));

    assert!(
        Arc::ptr_eq(&<Arc<u32> as Injectable>::from_stored(&root), &built),
        "a later replace carries the rebound flag forward"
    );
    assert_eq!(*consumer.get(), 10);
}

#[test]
fn a_replace_racing_a_rebind_keeps_the_rebound_flag() {
    let (root, built, rebind) = root_with_pending_rebind();
    let consumer = <Dep<u32> as Injectable>::from_stored(&root);

    race::at_next(race::Point::BeforePublish, move || rebind.commit());
    consumer.replace(Arc::new(9));

    assert!(
        Arc::ptr_eq(&<Arc<u32> as Injectable>::from_stored(&root), &built),
        "the replace that lost to the rebind republishes with the rebound flag"
    );
    assert_eq!(*consumer.get(), 9, "the replace lands after the rebind");
}

#[test]
fn a_rebind_keeps_the_instance_its_publish_displaced() {
    let (root, _, rebind) = root_with_pending_rebind();
    let consumer = <Dep<u32> as Injectable>::from_stored(&root);
    let replaced = Arc::new(9_u32);
    let racing = (consumer.clone(), Arc::clone(&replaced));

    race::at_next(race::Point::BeforePublish, move || {
        racing.0.replace(racing.1)
    });
    rebind.commit();

    assert!(
        Arc::ptr_eq(&<Arc<u32> as Injectable>::from_stored(&root), &replaced),
        "the root keeps the instance of the replace that landed before the rebind's publish"
    );
    assert_eq!(*consumer.get(), 8, "the rebind lands after the replace");
}

#[test]
fn a_read_before_a_rebind_keeps_its_instance_sees_the_displaced_instance() {
    let (root, _, rebind) = root_with_pending_rebind();
    let consumer = <Dep<u32> as Injectable>::from_stored(&root);
    let reader = root.clone();
    let seen = Arc::new(std::sync::OnceLock::new());
    let seen_in_hook = Arc::clone(&seen);

    consumer.replace(Arc::new(9));
    race::at_next(race::Point::BeforeKeep, move || {
        seen_in_hook
            .set(*<Arc<u32> as Injectable>::from_stored(&reader))
            .expect("the hook runs once");
    });
    rebind.commit();

    assert_eq!(
        seen.get(),
        Some(&9),
        "a read after the rebind published, before the root kept the instance, finds it"
    );
    assert_eq!(*<Arc<u32> as Injectable>::from_stored(&root), 9);
    assert_eq!(*consumer.get(), 8);
}

#[test]
fn a_rebind_racing_replaces_is_never_lost() {
    let (root, _, rebind) = root_with_pending_rebind();

    std::thread::scope(|scope| {
        for writer in 0..4_u32 {
            let consumer = <Dep<u32> as Injectable>::from_stored(&root);

            scope.spawn(move || {
                for step in 0..1_000 {
                    consumer.replace(Arc::new(100 + writer * 1_000 + step));
                }
            });
        }

        scope.spawn(move || rebind.commit());
    });

    let own = <Arc<u32> as Injectable>::from_stored(&root);
    let latest = <Dep<u32> as Injectable>::from_stored(&root).snapshot();

    assert!(
        !Arc::ptr_eq(&own, &latest),
        "the root reads its own instance, not the cell's latest, so no replace dropped the flag"
    );
    assert_ne!(*own, 8, "the root never reads the rebind's instance");
}

#[test]
fn cells_of_different_slots_are_told_apart() {
    let root = <Arc<u32> as Injectable>::into_stored(Arc::new(7));
    let held = <Arc<u32> as Injectable>::live_cell(&root).expect("a root slot has a cell");
    let shared = <Dep<u32> as Injectable>::live_cell(&<Dep<u32> as Injectable>::from_stored(&root))
        .expect("a Dep has a cell");
    let other = LiveCell::of(&Live::new(Arc::new(7_u32)));
    let other_type = LiveCell::of(&Live::new(Arc::new(7_u64)));

    assert!(
        held.same_cell(&shared),
        "a Dep read from a root shares its cell"
    );
    assert!(!held.same_cell(&other));
    assert!(!held.same_cell(&other_type));
}

#[test]
fn a_dyn_trait_live_fits_inline_storage() {
    let live: Live<dyn std::fmt::Display + Send + Sync> = Live::new(Arc::new(7_u32));

    live.replace(Arc::new("eight"));

    assert!(size_of::<Live<dyn std::fmt::Display + Send + Sync>>() <= size_of::<[usize; 3]>());
    assert_eq!(live.get().to_string(), "eight");
    assert_eq!(live.snapshot().to_string(), "eight");
}
