use upwell_core::type_id_of;

use super::*;

/// An implementation of a spec.
struct Ledger;

static LEDGER_API: SpecDescriptor = SpecDescriptor::new("ledger");

const LEDGER: SpecImplDescriptor =
    SpecImplDescriptor::new(&LEDGER_API, TypeDescriptor::of::<Ledger>("Ledger"));

#[test]
fn a_descriptor_joins_the_spec_and_the_type_that_implements_it() {
    assert_eq!(LEDGER.spec.id, "ledger");
    assert_eq!(LEDGER.subject.type_id, type_id_of::<Ledger>());
    assert_eq!(LEDGER.subject.name, "Ledger");
    assert_eq!(LEDGER.address, "ledger");
    assert!(LEDGER.source.is_none());
}

#[test]
fn an_address_of_its_own_changes_nothing_else() {
    let accounts = LEDGER.with_address("accounts");

    assert_eq!(accounts.address, "accounts");
    assert_eq!(accounts.spec.id, "ledger");
    assert_eq!(accounts.subject.type_id, type_id_of::<Ledger>());
}

#[test]
fn a_recorded_source_changes_nothing_else() {
    let source = upwell_core::item_source!("Ledger");
    let located = LEDGER.with_source(source);

    assert_eq!(located.source, Some(source));
    assert_eq!(located.spec.id, LEDGER.spec.id);
    assert_eq!(located.subject.type_id, LEDGER.subject.type_id);
}
