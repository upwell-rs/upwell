//! Which running constructions wait for which others, so one that would wait for itself is
//! refused instead.
//!
//! A [`Construction`] is something built at most once at a time that other requests wait for: a
//! slot built on demand, or the first resolution of a [`Lazy`](crate::Lazy). While one runs, it
//! is the task's current construction, and everything it requests is recorded in [`WAITS`] as a
//! wait of its own before it starts waiting. Recording a wait and looking for the cycle it would
//! complete happen under one lock, so of two tasks closing a cycle together the second sees the
//! first. A request made outside every construction is never recorded: nothing can wait for it.
//!
//! The record is one per process because a chain of waits can cross scope instances: a child's
//! component waits for one of its parent, and though none of the parent's can declare a dependency
//! on the child, its factory can resolve from an open child scope it holds. The record is touched
//! only when a running construction requests something still unbuilt.
//!
//! Work a factory moves to another task does not know the construction it belongs to, so a cycle
//! through a spawned task the factory awaits is not seen.
//!
//! A transient component and a [`Fresh`](crate::Fresh) rebuild are built anew for every request,
//! so nothing waits for one and it is no construction. Those running inside a construction are
//! named in the cycles their requests are part of; [`nesting`](super::nesting) bounds the ones
//! that only run each other.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::{Mutex, MutexGuard};

use super::nesting::names_within;
use crate::error::{ConstructionCycle, Error};

tokio::task_local! {
    /// The innermost construction the task is running.
    static RUNNING: Construction;
}

static WAITS: Mutex<Waits> = Mutex::new(Waits {
    recorded: BTreeMap::new(),
    next: 0,
});

/// The identity of a [`Construction`]: the address of the cell or lock that admits one build of
/// it at a time, which stays in place while anything builds it or waits for it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct ConstructionId(usize);

/// Something built at most once at a time, which concurrent requests wait for.
#[derive(Clone, Copy)]
pub(crate) struct Construction {
    id: ConstructionId,
    name: Name,
}

/// What a step of a cycle is called.
#[derive(Clone, Copy)]
enum Name {
    /// A component, by its name.
    Component(&'static str),
    /// A lazy dependency, by what it resolves to.
    Lazy(&'static str),
}

/// A wait of the construction `from` for `to`, requested through `via` when another component
/// needing `to` was asked for. `nested` names the unshared builds running in `from` that made the
/// request, innermost first.
struct Wait {
    from: Construction,
    nested: Vec<&'static str>,
    via: Option<&'static str>,
    to: Construction,
}

/// The waits of running constructions, by who waits and the order they were recorded in.
struct Waits {
    recorded: BTreeMap<(ConstructionId, u64), Wait>,
    next: u64,
}

/// A recorded wait, over once this is dropped.
#[must_use = "a wait is recorded only until its guard is dropped"]
pub(crate) struct Waiting {
    key: (ConstructionId, u64),
}

impl ConstructionId {
    /// The task's current construction, if it runs one.
    pub(super) fn running() -> Option<Self> {
        RUNNING.try_with(|running| running.id).ok()
    }

    fn of<T>(guard: &T) -> Self {
        Self(std::ptr::from_ref(guard).addr())
    }
}

impl Construction {
    /// The build of the component `name`, of which `cell` admits one at a time.
    pub(crate) fn of_component<T>(cell: &T, name: &'static str) -> Self {
        Self {
            id: ConstructionId::of(cell),
            name: Name::Component(name),
        }
    }

    /// The first resolution of a lazy dependency on `target`, of which `lock` admits one at a
    /// time.
    pub(crate) fn of_lazy<T>(lock: &T, target: &'static str) -> Self {
        Self {
            id: ConstructionId::of(lock),
            name: Name::Lazy(target),
        }
    }

    /// Runs `build`, which builds this construction, as the task's current one.
    pub(crate) fn run<F: Future>(self, build: F) -> impl Future<Output = F::Output> {
        RUNNING.scope(self, build)
    }

    /// Records, until the returned guard is dropped, that the task's current construction waits
    /// for this one, requested through the component `via` that needs it. Records nothing
    /// outside a construction.
    ///
    /// # Errors
    ///
    /// [`Error::ConstructionCycle`] when this construction already waits for the current one,
    /// directly or through others, or is the current one.
    pub(crate) fn wait(self, via: Option<&'static str>) -> crate::Result<Option<Waiting>> {
        let Ok(from) = RUNNING.try_with(|running| *running) else {
            return Ok(None);
        };

        waits()
            .record(Wait {
                from,
                nested: names_within(from.id),
                via,
                to: self,
            })
            .map(Some)
    }
}

impl Name {
    fn component(&self) -> Option<&'static str> {
        match self {
            Self::Component(name) => Some(name),
            Self::Lazy(_) => None,
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            Self::Component(name) | Self::Lazy(name) => name,
        }
    }
}

impl Wait {
    /// The components between `from` and `to` the request was made through, last first.
    fn requested_through(&self) -> impl Iterator<Item = Name> {
        self.via
            .iter()
            .chain(&self.nested)
            .copied()
            .map(Name::Component)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        waits().recorded.remove(&self.key);
    }
}

impl Waits {
    /// Records `wait` unless it completes a cycle.
    fn record(&mut self, wait: Wait) -> crate::Result<Waiting> {
        let key = (wait.from.id, self.next);

        if let Some(names) = self.names_to(wait.to, wait.from.id, &mut BTreeSet::new()) {
            return Err(Error::ConstructionCycle(Box::new(ConstructionCycle {
                components: cycle_names(&wait, names),
            })));
        }

        self.next += 1;
        self.recorded.insert(key, wait);

        Ok(Waiting { key })
    }

    /// The names on a chain of waits from `start` to `goal`, last first and without `goal`, or
    /// `None` when `start` does not wait for `goal`. `visited` holds the constructions already
    /// known not to.
    fn names_to(
        &self,
        start: Construction,
        goal: ConstructionId,
        visited: &mut BTreeSet<ConstructionId>,
    ) -> Option<Vec<Name>> {
        if start.id == goal {
            return Some(Vec::new());
        }

        for wait in self.waits_of(start.id) {
            if !visited.insert(wait.to.id) {
                continue;
            }

            if let Some(mut names) = self.names_to(wait.to, goal, visited) {
                names.extend(wait.requested_through());
                names.push(start.name);

                return Some(names);
            }
        }

        None
    }

    fn waits_of(&self, id: ConstructionId) -> impl Iterator<Item = &Wait> {
        self.recorded
            .range((id, 0)..=(id, u64::MAX))
            .map(|(_, wait)| wait)
    }
}

/// The components of the cycle `closing` completes, starting with the one whose factory made the
/// refused request, given the names on the way back to it, last first.
///
/// A component named by consecutive steps is listed once. Lazy dependencies are left out, as
/// the components around them are named, unless the cycle has no other step.
///
/// On the way around the cycle the constructions and builds that made the refused request come
/// first, so the list is turned to start with the last of them. A lazy dependency that made the
/// request itself has the component whose factory awaits it at the end.
fn cycle_names(closing: &Wait, mut names: Vec<Name>) -> Vec<&'static str> {
    let requesters = closing.from.name.component().iter().count() + closing.nested.len();

    names.extend(closing.requested_through());
    names.push(closing.from.name);
    names.reverse();

    let mut components: Vec<&'static str> = names.iter().filter_map(Name::component).collect();

    if components.is_empty() {
        components.extend(names.iter().map(Name::as_str));
    } else if requesters == 0 {
        components.rotate_right(1);
    } else {
        components.rotate_left(requesters - 1);
    }

    components.dedup();

    if components.len() > 1 && components.first() == components.last() {
        components.pop();
    }

    components
}

fn waits() -> MutexGuard<'static, Waits> {
    WAITS
        .lock()
        .expect("recording a construction's waits never panics")
}

#[cfg(test)]
mod tests;
