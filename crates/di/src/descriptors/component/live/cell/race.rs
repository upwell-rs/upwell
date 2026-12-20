//! Test-only hooks that land a racing publish at a fixed point of a [`SwapCell`](super::SwapCell)
//! publish, so the races they cover have deterministic tests.

use std::cell::RefCell;

/// Where a hook runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Point {
    /// In a publish attempt, after it read the cell and before it publishes.
    BeforePublish,
    /// In the first rebind, after its publish won and before the root keeps the displaced
    /// instance.
    BeforeKeep,
}

/// A hook and the point it runs at.
type Hook = (Point, Box<dyn FnOnce()>);

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// Runs `hook` once, the next time this thread reaches `point`.
pub(in super::super) fn at_next(point: Point, hook: impl FnOnce() + 'static) {
    HOOK.with(|slot| *slot.borrow_mut() = Some((point, Box::new(hook))));
}

/// Runs the hook set for `point`. It is taken before it runs, so a publish the hook makes runs
/// no hook.
pub(super) fn run(point: Point) {
    let hook = HOOK.with(|slot| {
        let mut slot = slot.borrow_mut();

        match slot.as_ref() {
            Some((at, _)) if *at == point => slot.take().map(|(_, hook)| hook),
            _ => None,
        }
    });

    if let Some(hook) = hook {
        hook();
    }
}
