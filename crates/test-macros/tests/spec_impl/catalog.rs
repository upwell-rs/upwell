//! What the descriptor catalog lists for the implementations of the specs.

use std::path::Path;

use upwell::{SpecImplDescriptor, UpwellDescriptor as _, catalog};

use super::Ledger;

#[test]
fn the_catalog_lists_the_specs_of_a_type_beside_its_other_descriptors() {
    let mut kinds: Vec<_> = catalog::of::<Ledger>()
        .map(|entry| entry.kind.name)
        .collect();
    let mut specs: Vec<_> = catalog::lookup::<Ledger, SpecImplDescriptor>()
        .map(|implementation| {
            let source = implementation.source.map(|source| source.item);

            (implementation.spec.id, implementation.subject.name, source)
        })
        .collect();

    kinds.sort_unstable();
    specs.sort_unstable();

    assert_eq!(
        kinds,
        ["component", "factory", "hook", "spec_impl", "spec_impl"]
    );
    assert_eq!(
        specs,
        [
            ("health_api", "Ledger", Some("Ledger")),
            ("ledger_api", "Ledger", Some("Ledger")),
        ]
    );
}

#[test]
fn every_spec_entry_has_its_implementation_as_contributor() {
    let fixtures_file = Path::new(file!())
        .parent()
        .expect("this module has a directory")
        .with_extension("rs");
    let fixtures_module = module_path!().strip_suffix("::catalog");
    let mut contributors: Vec<_> = catalog::of::<Ledger>()
        .filter(|entry| entry.kind.name == SpecImplDescriptor::KIND)
        .filter_map(|entry| entry.contributor)
        .map(|contributor| (contributor.location, contributor.module_path))
        .collect();
    let mut implementations: Vec<_> = catalog::lookup::<Ledger, SpecImplDescriptor>()
        .filter_map(|implementation| implementation.source)
        .map(|source| (source.location, source.module_path))
        .collect();

    contributors.sort_by_key(|(location, _)| location.line);
    implementations.sort_by_key(|(location, _)| location.line);

    assert_eq!(contributors.len(), 2);
    assert_eq!(contributors, implementations);

    for (location, module_path) in contributors {
        assert_eq!(Path::new(location.file), fixtures_file);
        assert_eq!(Some(module_path), fixtures_module);
    }
}
