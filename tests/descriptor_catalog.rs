//! The descriptor catalog over generated entries and the entries of a descriptor kind that
//! another crate defines.

use upwell::catalog::{self, CatalogEntry};
use upwell::{ComponentDescriptor, ComponentFactoryDescriptor, HookDescriptor, component, methods};
use upwell_fixture_descriptor_kind::{AUDIT, BILLING, Invoices, Owner};

/// A second component, with an `#[init]` factory and two hooks.
#[component]
struct Ledger;

#[methods]
impl Ledger {
    #[init]
    fn open() -> Self {
        Self
    }

    #[hook(upwell::Startup)]
    async fn load(&self) {}

    #[hook(upwell::Shutdown)]
    async fn flush(&self) {}
}

/// A component whose `#[methods]` block names it through a path.
#[component]
struct Journal;

#[methods]
impl self::Journal {
    #[init]
    fn open() -> Self {
        Self
    }

    #[hook(upwell::Startup)]
    async fn load(&self) {}
}

/// The kind names of the entries that describe `T`, sorted because the catalog has no order.
fn kinds<T: 'static>() -> Vec<&'static str> {
    let mut kinds: Vec<_> = catalog::of::<T>().map(|entry| entry.kind.name).collect();

    kinds.sort_unstable();

    kinds
}

#[test]
fn a_component_lists_itself_its_hook_and_the_descriptors_of_another_crate() {
    assert_eq!(kinds::<Invoices>(), ["component", "hook", "owner", "owner"]);
}

#[test]
fn a_typed_lookup_gives_exactly_the_descriptors_of_that_kind() {
    let mut owners: Vec<Owner> = catalog::lookup::<Invoices, Owner>().copied().collect();

    owners.sort();

    assert_eq!(owners, [AUDIT, BILLING]);
}

#[test]
fn a_generated_entry_carries_the_descriptor_of_its_kind() {
    let components: Vec<_> = catalog::lookup::<Invoices, ComponentDescriptor>()
        .map(|component| component.name)
        .collect();
    let hooks: Vec<_> = catalog::lookup::<Invoices, HookDescriptor>()
        .map(|hook| hook.source.map(|source| source.item))
        .collect();

    assert_eq!(components, ["Invoices"]);
    assert_eq!(hooks, [Some("Invoices::open")]);
}

#[test]
fn every_factory_and_hook_of_a_component_is_an_entry_of_its_own() {
    let factories: Vec<_> = catalog::lookup::<Ledger, ComponentFactoryDescriptor>()
        .map(|factory| factory.id)
        .collect();

    assert_eq!(kinds::<Ledger>(), ["component", "factory", "hook", "hook"]);
    assert_eq!(factories, ["init:open"]);
}

#[test]
fn a_generated_entry_names_the_subject_as_its_contributor() {
    let contributors: Vec<_> = catalog::of::<Ledger>()
        .filter_map(|entry: &CatalogEntry| entry.contributor)
        .map(|source| (source.item, source.location.file))
        .collect();

    assert_eq!(contributors, [("Ledger", file!()); 4]);
}

#[test]
fn a_path_self_type_is_named_like_its_component() {
    let mut entries: Vec<_> = catalog::of::<Journal>()
        .map(|entry| {
            (
                entry.kind.name,
                entry.subject.name,
                entry.contributor.map(|source| source.item),
            )
        })
        .collect();

    entries.sort_unstable();

    assert_eq!(
        entries,
        [
            ("component", "Journal", Some("Journal")),
            ("factory", "Journal", Some("Journal")),
            ("hook", "Journal", Some("Journal")),
        ]
    );
}
