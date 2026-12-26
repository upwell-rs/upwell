//! The implementations of a spec whose type is not registered for a spec it extends.

use std::collections::HashMap;
use std::fmt;

use upwell_core::{CatalogEntry, TypeDescriptor};
use upwell_spec::SpecDescriptor;

use super::entries;
use crate::descriptors::SpecImplDescriptor;

#[cfg(test)]
mod tests;

/// An implementation of a spec whose type has no registered implementation of a spec it extends.
///
/// The type does implement the extended spec, or it would not compile, but that `impl` block does
/// not have the protocol's macro, so no call reaches the extended spec's operations. The
/// [`Display`](fmt::Display) form says so.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct MissingExtendedImpl {
    /// The type that implements both specs.
    pub subject: TypeDescriptor,
    /// The spec the type is registered for.
    pub spec: &'static SpecDescriptor,
    /// The extended spec it is not registered for.
    pub extended: &'static SpecDescriptor,
}

impl fmt::Display for MissingExtendedImpl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` implements the spec `{}`, but its implementation of the extended spec `{}` is not \
             registered: add the protocol's macro to that `impl` block",
            (self.subject.type_name)(),
            self.spec.name,
            self.extended.name
        )
    }
}

/// Returns every catalogued implementation of an extending spec whose type has no catalogued
/// implementation of an extended one, in no particular order.
///
/// A protocol's server calls it when it starts and refuses what it lists, since a forgotten macro
/// on an `impl` block is no compile error. A spec that is extended through another one that is
/// missing too is listed as well, each beside the implementation that is registered.
///
/// It reads the entries the macros generate. When [`GENERATED`](super::GENERATED) is `false` it sees
/// only entries that were registered by hand, so an empty list then says nothing. Specs that share
/// their id, version, protocol, crate name and name count as one. So do all uses of a generic spec:
/// a type that extends `Crud<User>` and is registered for `Crud<Order>` alone is not listed.
#[must_use]
pub fn missing_extended_impls() -> Vec<MissingExtendedImpl> {
    missing_among(entries().filter_map(CatalogEntry::downcast))
}

/// Returns what is missing if `implementations` are all there are.
fn missing_among(
    implementations: impl Iterator<Item = &'static SpecImplDescriptor>,
) -> Vec<MissingExtendedImpl> {
    let mut by_type: HashMap<_, Vec<&SpecImplDescriptor>> = HashMap::new();

    for implementation in implementations {
        by_type
            .entry(implementation.subject.type_id)
            .or_default()
            .push(implementation);
    }

    by_type
        .values()
        .flat_map(|implementations| {
            let registered: Vec<_> = implementations.iter().map(|it| it.spec).collect();

            implementations.iter().flat_map(move |implementation| {
                unregistered(implementation.spec, &registered)
                    .into_iter()
                    .map(|extended| MissingExtendedImpl {
                        subject: implementation.subject,
                        spec: implementation.spec,
                        extended,
                    })
            })
        })
        .collect()
}

/// The specs `spec` extends, directly or through one that is in the result, that are not in
/// `registered`. What a registered spec extends is left to that spec.
fn unregistered(
    spec: &'static SpecDescriptor,
    registered: &[&'static SpecDescriptor],
) -> Vec<&'static SpecDescriptor> {
    let mut missing: Vec<&'static SpecDescriptor> = Vec::new();
    let mut pending: Vec<_> = spec.extends.iter().rev().copied().collect();

    while let Some(extended) = pending.pop() {
        let seen = registered
            .iter()
            .chain(&missing)
            .any(|known| same_spec(known, extended));

        if seen {
            continue;
        }

        missing.push(extended);
        pending.extend(extended.extends.iter().rev());
    }

    missing
}

/// Whether two descriptors stand for one spec. It asks more than their equality, which is by id and
/// version, so that an unrelated spec with both does not hide a missing implementation.
fn same_spec(left: &SpecDescriptor, right: &SpecDescriptor) -> bool {
    left == right
        && left.protocol == right.protocol
        && left.crate_name == right.crate_name
        && left.name == right.name
}
