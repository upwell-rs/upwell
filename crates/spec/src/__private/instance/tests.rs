use super::*;

/// A spec that says everything its identity is made of.
const LEDGER: SpecDescriptor = SpecDescriptor::new("ledger")
    .name("LedgerApi")
    .protocol("rpc")
    .defined_in("books", "1.0.0");

#[test]
fn a_spec_of_another_version_of_its_crate_is_the_same_one_in_a_constant() {
    const NEWER: SpecDescriptor = SpecDescriptor::new("ledger")
        .name("LedgerApi")
        .protocol("rpc")
        .defined_in("books", "2.0.0");

    const { assert_instance(&NEWER, &LEDGER) }
}

#[test]
#[should_panic(
    expected = "the `SpecInstance` is of the spec `health` (id `health`, version `1`, protocol ``, \
                crate ``), but the client is of the spec `LedgerApi` (id `ledger`, version `1`, \
                protocol `rpc`, crate `books`)"
)]
fn an_instance_of_another_spec_is_named_with_the_clients() {
    assert_instance(&SpecDescriptor::new("health"), &LEDGER);
}
