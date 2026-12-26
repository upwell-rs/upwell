use super::*;
use crate::descriptor::tests::{BOOKS, NEWER};

#[test]
fn a_spec_of_another_version_of_its_crate_is_the_same_one_in_a_constant() {
    const { assert_instance(&NEWER, &BOOKS) }
}

#[test]
#[should_panic(
    expected = "the `SpecInstance` is of the spec `health` (id `health`, version `1`, protocol ``, \
                crate ``), but the client is of the spec `LedgerApi` (id `ledger`, version `1`, \
                protocol `rpc`, crate `books`)"
)]
fn an_instance_of_another_spec_is_named_with_the_clients() {
    assert_instance(&SpecDescriptor::new("health"), &BOOKS);
}
