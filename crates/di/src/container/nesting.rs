//! Which unshared builds a build runs inside of, so one that only ever runs itself again is
//! refused instead of overflowing the stack.
//!
//! A transient component and a [`Fresh`](crate::Fresh) rebuild are built anew for every request,
//! so nothing waits for them and [`waits`](super::waits) sees no cycle in a factory that asks for
//! its own component: every request starts one more build. While such a build runs, it is the
//! task's innermost [`Nested`] build, and a build started inside it remembers it.
//!
//! A component may be built inside its own build and still finish: against another scope, or by a
//! factory that asks for itself only until something it reads has changed. A build is therefore
//! refused only once [`MAX_REPEATS`] builds around it already repeat a component. Builds that run
//! beside each other, on one task or several, are not nested and never count.
//!
//! As with waits, work a factory moves to another task is not known to run inside its build.

use std::any::TypeId;
use std::future::Future;
use std::iter;
use std::sync::Arc;

use super::waits::ConstructionId;
use crate::descriptors::ComponentDescriptor;
use crate::error::{ConstructionCycle, Error};

/// How many builds inside each other may repeat a component built further out.
///
/// A cycle is refused after as many levels as it has components and this many more. In an
/// unoptimized build a level takes 48 KiB of stack for a [`Fresh`](crate::Fresh) rebuild and 54 to
/// 57 KiB for a transient awaited through a [`Lazy`](crate::Lazy), besides what the factories use
/// themselves. A thread with the usual 2 MiB therefore holds cycles of about 25 components; a
/// longer one can overflow the stack before it is refused.
const MAX_REPEATS: usize = 8;

tokio::task_local! {
    /// The innermost unshared build the task is running.
    static INNERMOST: Nested;
}

/// A running build of a component whose instance no other request shares.
///
/// Only a build another one starts inside it allocates, to keep it as that build's `outer`.
#[derive(Clone)]
struct Nested {
    component: TypeId,
    name: &'static str,
    /// The construction the task was running when the build started.
    within: Option<ConstructionId>,
    outer: Option<Arc<Nested>>,
    /// How many builds, from the outermost to this one, repeat a component built further out.
    repeats: usize,
}

/// Runs `build`, which builds an instance of `component` for one request alone, as the task's
/// innermost unshared build.
///
/// # Errors
///
/// [`Error::ConstructionCycle`] when the build repeats one it runs inside of and
/// [`MAX_REPEATS`] builds around it already do; otherwise the error of `build`.
pub(super) async fn build_nested<T>(
    component: &ComponentDescriptor,
    build: impl Future<Output = crate::Result<T>>,
) -> crate::Result<T> {
    let nested = Nested::start(component)?;

    INNERMOST.scope(nested, build).await
}

/// The names of the unshared builds the task runs directly in the construction `within`,
/// innermost first.
pub(super) fn names_within(within: ConstructionId) -> Vec<&'static str> {
    INNERMOST
        .try_with(|innermost| {
            innermost
                .outwards()
                .take_while(|nested| nested.within == Some(within))
                .map(|nested| nested.name)
                .collect()
        })
        .unwrap_or_default()
}

impl Nested {
    fn start(component: &ComponentDescriptor) -> crate::Result<Self> {
        let outer = INNERMOST
            .try_with(|innermost| Arc::new(innermost.clone()))
            .ok();
        let type_id = component.ty.type_id;
        let mut repeats = 0;

        if let Some(outer) = &outer {
            let repeated = outer.outwards().any(|nested| nested.component == type_id);

            if repeated && outer.repeats == MAX_REPEATS {
                return Err(outer.cycle_to(type_id, component.name));
            }

            repeats = outer.repeats + usize::from(repeated);
        }

        Ok(Self {
            component: type_id,
            name: component.name,
            within: ConstructionId::running(),
            outer,
            repeats,
        })
    }

    /// The cycle a build of `component`, called `name`, inside this one completes, starting
    /// with this one, whose factory asked for it.
    fn cycle_to(&self, component: TypeId, name: &'static str) -> Error {
        let mut components: Vec<&'static str> = self
            .outwards()
            .take_while(|nested| nested.component != component)
            .map(|nested| nested.name)
            .collect();

        components.push(name);
        components[1..].reverse();

        Error::ConstructionCycle(Box::new(ConstructionCycle { components }))
    }

    /// This build and the ones it runs inside of, innermost first.
    fn outwards(&self) -> impl Iterator<Item = &Self> {
        iter::successors(Some(self), |nested| nested.outer.as_deref())
    }
}
