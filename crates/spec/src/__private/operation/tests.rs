use super::*;
use crate::{OpDescriptor, Shape};

/// A spec with two operations.
const LEDGER: SpecDescriptor = SpecDescriptor::new("ledger").ops(&[
    OpDescriptor::new("record", Shape::Unary),
    OpDescriptor::new("close", Shape::Unary),
]);

#[test]
fn every_operation_of_the_spec_passes_in_a_constant() {
    const { assert_operation(&LEDGER, "LedgerApi", "record") }
    const { assert_operation(&LEDGER, "LedgerApi", "close") }
}

#[test]
#[should_panic(
    expected = "`total` is not an operation of the spec `specs::LedgerApi`, so it cannot have \
                context parameters"
)]
fn a_method_that_is_no_operation_is_named_with_the_spec() {
    assert_operation(&LEDGER, "specs::LedgerApi", "total");
}
