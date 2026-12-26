use super::{OpDescriptor, SpecDescriptor};
use crate::Shape;

const CHILD_OPS: &[OpDescriptor] = &[
    OpDescriptor::new("record", Shape::Unary),
    OpDescriptor::new("watch", Shape::ServerStreaming),
];

static PARENT: SpecDescriptor = SpecDescriptor::new("health")
    .name("Health")
    .protocol("rpc")
    .defined_in("upwell-health", "0.1.0")
    .ops(&[OpDescriptor::new("check", Shape::Unary)]);

static CHILD: SpecDescriptor = SpecDescriptor::new("ledger")
    .version("2")
    .name("Ledger")
    .protocol("rpc")
    .defined_in("upwell-ledger", "0.2.0")
    .ops(CHILD_OPS)
    .extends(&[&PARENT]);

#[test]
fn every_setter_sets_its_field() {
    assert_eq!(CHILD.id, "ledger");
    assert_eq!(CHILD.version, "2");
    assert_eq!(CHILD.name, "Ledger");
    assert_eq!(CHILD.protocol, "rpc");
    assert_eq!(CHILD.crate_name, "upwell-ledger");
    assert_eq!(CHILD.crate_version, "0.2.0");
    assert_eq!(CHILD.ops, CHILD_OPS);
    assert_eq!(CHILD.extends.len(), 1);
    assert_eq!(CHILD.extends[0].id, "health");
}

#[test]
fn new_fills_in_the_defaults() {
    let spec = SpecDescriptor::new("ledger");

    assert_eq!(spec.id, "ledger");
    assert_eq!(spec.version, "1");
    assert_eq!(spec.name, "ledger");
    assert_eq!(spec.protocol, "");
    assert_eq!(spec.crate_name, "");
    assert_eq!(spec.crate_version, "");
    assert!(spec.ops.is_empty());
    assert!(spec.extends.is_empty());
}

#[test]
fn a_spec_is_identified_by_its_id_and_version() {
    let ledger = SpecDescriptor::new("ledger").version("2");

    assert_eq!(ledger, CHILD);
    assert_ne!(ledger, SpecDescriptor::new("ledger"));
    assert_ne!(ledger, SpecDescriptor::new("health").version("2"));
}

/// A spec that says everything its identity is made of.
pub(crate) const BOOKS: SpecDescriptor = SpecDescriptor::new("ledger")
    .name("LedgerApi")
    .protocol("rpc")
    .defined_in("books", "1.0.0");

/// [`BOOKS`] as a later version of its crate defines it.
pub(crate) const NEWER: SpecDescriptor = SpecDescriptor::new("ledger")
    .name("LedgerApi")
    .protocol("rpc")
    .defined_in("books", "2.0.0");

#[test]
fn a_spec_of_another_version_of_its_crate_is_the_same_one_in_a_constant() {
    const { assert!(NEWER.is_same_spec(&BOOKS)) }
}

#[test]
fn every_part_of_the_identity_tells_specs_apart() {
    let others = [
        SpecDescriptor::new("journal")
            .name("LedgerApi")
            .protocol("rpc")
            .defined_in("books", "1.0.0"),
        SpecDescriptor::new("ledger")
            .version("2")
            .name("LedgerApi")
            .protocol("rpc")
            .defined_in("books", "1.0.0"),
        SpecDescriptor::new("ledger")
            .name("LedgerApi")
            .protocol("http")
            .defined_in("books", "1.0.0"),
        SpecDescriptor::new("ledger")
            .name("LedgerApi")
            .protocol("rpc")
            .defined_in("audit", "1.0.0"),
        SpecDescriptor::new("ledger")
            .name("AuditApi")
            .protocol("rpc")
            .defined_in("books", "1.0.0"),
    ];

    for other in others {
        assert!(!BOOKS.is_same_spec(&other), "{other:?}");
    }
}
