//! The descriptor catalog over generated entries and the entries of a descriptor kind that
//! another crate defines.

use upwell::catalog::{self, CatalogEntry, Contributor};
use upwell::{
    ComponentDescriptor, ComponentFactoryDescriptor, HookDescriptor, UpwellDescriptor, component,
    methods,
};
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
    assert_eq!(
        kinds::<Invoices>(),
        ["component", "hook", Owner::KIND, Owner::KIND]
    );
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

/// The kind name and contributor of every entry that describes `T`, in source order.
fn contributors<T: 'static>() -> Vec<(&'static str, Contributor)> {
    let mut contributors: Vec<_> = catalog::of::<T>()
        .filter_map(|entry: &CatalogEntry| Some((entry.kind.name, entry.contributor?)))
        .collect();

    contributors.sort_by_key(|(_, contributor)| contributor.location.line);

    contributors
}

#[test]
fn the_entries_of_one_block_have_their_own_contributors() {
    let contributors = contributors::<Ledger>();
    let kinds: Vec<_> = contributors.iter().map(|(kind, _)| *kind).collect();
    let mut lines: Vec<_> = contributors
        .iter()
        .map(|(_, contributor)| contributor.location.line)
        .collect();
    let mut hooks: Vec<_> = catalog::lookup::<Ledger, HookDescriptor>()
        .filter_map(|hook| hook.source.map(|source| source.location))
        .collect();

    lines.dedup();
    hooks.sort_by_key(|location| location.line);

    assert_eq!(kinds, ["component", "factory", "hook", "hook"]);
    assert_eq!(lines.len(), 4);
    assert_eq!(
        [contributors[2].1.location, contributors[3].1.location],
        hooks[..]
    );

    for (_, contributor) in contributors {
        assert_eq!(contributor.location.file, file!());
        assert_eq!(contributor.module_path, module_path!());
    }
}

#[test]
fn a_build_with_tooling_says_that_generated_entries_exist() {
    const { assert!(catalog::GENERATED) }
}

#[test]
fn a_path_self_type_is_named_like_its_component() {
    let mut entries: Vec<_> = catalog::of::<Journal>()
        .map(|entry| (entry.kind.name, entry.subject.name))
        .collect();

    entries.sort_unstable();

    assert_eq!(
        entries,
        [
            ("component", "Journal"),
            ("factory", "Journal"),
            ("hook", "Journal"),
        ]
    );
}
