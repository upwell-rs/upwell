use super::*;

/// The components of the cycle `waiting` was refused for, if it was.
fn refused(waiting: crate::Result<Option<Waiting>>) -> Option<Vec<&'static str>> {
    match waiting {
        Err(Error::ConstructionCycle { components }) => Some(components),
        _ => None,
    }
}

#[tokio::test]
async fn a_request_outside_every_construction_records_nothing() {
    let cell = 0_u8;
    let construction = Construction::of_component(&cell, "a");

    let waiting = construction
        .wait(None)
        .expect("nothing waits for the request");

    assert!(waiting.is_none());
}

#[tokio::test]
async fn a_wait_completing_a_cycle_across_others_is_refused_with_its_path() {
    let cells = [0_u8; 3];
    let first = Construction::of_component(&cells[0], "a");
    let second = Construction::of_component(&cells[1], "b");
    let third = Construction::of_component(&cells[2], "c");

    let _first_waits = first.run(async { second.wait(Some("needs b")) }).await;
    let second_waits = second.run(async { third.wait(Some("c")) }).await;
    let closing = third.run(async { first.wait(None) }).await;

    assert_eq!(refused(closing), Some(vec!["c", "a", "needs b", "b"]));

    drop(second_waits);

    let reopened = third.run(async { first.wait(None) }).await;

    assert!(
        reopened.is_ok_and(|waiting| waiting.is_some()),
        "a wait that is over completes no cycle"
    );
}

#[tokio::test]
async fn lazy_dependencies_are_named_only_in_a_cycle_without_components() {
    let cells = [0_u8; 2];
    let lazy = Construction::of_lazy(&cells[0], "dyn B");
    let component = Construction::of_component(&cells[1], "a");

    let alone = lazy.run(async { lazy.wait(None) }).await;
    let _component_waits = component.run(async { lazy.wait(None) }).await;
    let beside = lazy.run(async { component.wait(Some("b")) }).await;

    assert_eq!(refused(alone), Some(vec!["dyn B"]));
    assert_eq!(
        refused(beside),
        Some(vec!["a", "b"]),
        "the component whose factory asked comes first"
    );
}

#[tokio::test]
async fn one_of_several_waits_of_a_construction_completes_a_cycle() {
    let cells = [0_u8; 3];
    let first = Construction::of_component(&cells[0], "a");
    let second = Construction::of_component(&cells[1], "b");
    let third = Construction::of_component(&cells[2], "c");

    let _beside = first.run(async { third.wait(None) }).await;
    let _towards = first.run(async { second.wait(None) }).await;
    let shared = second.run(async { third.wait(None) }).await;
    let closing = second.run(async { first.wait(None) }).await;

    assert!(
        shared.is_ok_and(|waiting| waiting.is_some()),
        "two constructions may wait for the same one"
    );
    assert_eq!(refused(closing), Some(vec!["b", "a"]));
}

#[tokio::test]
async fn a_construction_waiting_for_itself_is_refused() {
    let cell = 0_u8;
    let construction = Construction::of_component(&cell, "a");

    let direct = construction.run(async { construction.wait(None) }).await;
    let through = construction
        .run(async { construction.wait(Some("b")) })
        .await;

    assert_eq!(refused(direct), Some(vec!["a"]));
    assert_eq!(refused(through), Some(vec!["a", "b"]));
}
