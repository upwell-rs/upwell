use super::*;
use crate::__private::message::CAPACITY;

/// A spec of the protocol `rpc`.
const LEDGER: SpecDescriptor = SpecDescriptor::new("ledger").protocol("rpc");

#[test]
fn a_spec_of_the_protocol_passes_in_a_constant() {
    const { assert_protocol(&LEDGER, "LedgerApi", "rpc") }
}

#[test]
#[should_panic(expected = "`specs::LedgerApi` is a spec of the protocol `rpc`, not `http`")]
fn a_spec_of_another_protocol_is_named_with_both() {
    assert_protocol(&LEDGER, "specs::LedgerApi", "http");
}

#[test]
#[should_panic(expected = "`LedgerApi` is a spec of the protocol `rpc`, not `rpg`")]
fn a_protocol_whose_name_is_as_long_is_another_one() {
    assert_protocol(&LEDGER, "LedgerApi", "rpg");
}

#[test]
#[should_panic(expected = "`` is a spec of the protocol `rpc`, not `http`")]
fn a_part_that_does_not_fit_is_left_out() {
    assert_protocol(&LEDGER, &"é".repeat(CAPACITY), "http");
}
