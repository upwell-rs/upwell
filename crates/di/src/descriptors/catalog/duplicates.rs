//! The implementations of one spec that are registered under the same address.

use std::collections::HashMap;
use std::fmt;

use upwell_core::CatalogEntry;

use super::entries;
use crate::descriptors::SpecImplDescriptor;

#[cfg(test)]
mod tests;

/// Two implementations of one spec under the same address.
///
/// A call to an operation of the spec at that address does not say which of them it means. Both may
/// be by one type, which implements a generic spec for two arguments. The [`Display`](fmt::Display)
/// form names both types and, where they are recorded, the places of the `impl` blocks.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct DuplicateSpecImpl {
    /// One of the implementations.
    pub first: &'static SpecImplDescriptor,
    /// The other one.
    pub second: &'static SpecImplDescriptor,
}

impl fmt::Display for DuplicateSpecImpl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the implementations of the spec `")?;
        f.write_str(self.first.spec.name)?;
        f.write_str("` by ")?;
        write_subject(self.first, f)?;
        f.write_str(" and by ")?;
        write_subject(self.second, f)?;

        write!(
            f,
            " are both registered at the address `{}`: give one of them another address",
            self.first.address
        )
    }
}

/// Writes the type of `implementation` and where its `impl` block is, if that is recorded.
fn write_subject(implementation: &SpecImplDescriptor, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "`{}`", (implementation.subject.type_name)())?;

    match implementation.source {
        Some(source) => write!(f, " ({}:{})", source.location.file, source.location.line),
        None => Ok(()),
    }
}

/// Returns every two catalogued implementations of one spec that have the same address, in no
/// particular order. Three with one address are three pairs.
///
/// Specs that share their id, version, protocol, crate name and name count as one, as for
/// [`missing_extended_impls`](super::missing_extended_impls). Two traits of one name in one crate at
/// one id are therefore one spec, and their implementations at one address are listed. Two specs at
/// one address are not, since a protocol may serve the operations of both below it.
///
/// The catalog is that of the whole program, so a protocol's server calls it when it starts and
/// refuses the pairs of which it serves both. It reads the entries the macros generate. When
/// [`GENERATED`](super::GENERATED) is `false` it sees only entries that were registered by hand, so
/// an empty list then says nothing.
#[must_use]
pub fn duplicate_spec_impls() -> Vec<DuplicateSpecImpl> {
    duplicates_among(entries().filter_map(CatalogEntry::downcast))
}

/// Returns the pairs with one address if `implementations` are all there are.
fn duplicates_among(
    implementations: impl Iterator<Item = &'static SpecImplDescriptor>,
) -> Vec<DuplicateSpecImpl> {
    let mut registered: HashMap<&str, Vec<&'static SpecImplDescriptor>> = HashMap::new();
    let mut duplicates = Vec::new();

    for second in implementations {
        let at_address = registered.entry(second.address).or_default();
        let of_one_spec = at_address
            .iter()
            .filter(|first| first.spec.is_same_spec(second.spec));

        duplicates.extend(of_one_spec.map(|first| DuplicateSpecImpl { first, second }));
        at_address.push(second);
    }

    duplicates
}
