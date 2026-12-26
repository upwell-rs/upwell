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
