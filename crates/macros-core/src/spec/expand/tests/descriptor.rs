//! The id of a spec, its descriptor and the names that reach it.

use super::*;

#[test]
fn the_id_is_recorded_in_the_descriptor() {
    let item: ItemTrait = parse_quote!(
        trait LedgerApi {}
    );
    let default = expansion(quote!(), item.clone());
    let named = expansion(quote!(id = "ledger"), item);

    assert!(default.contains(&quote!(new("ledger_api")).to_string()));
    assert!(named.contains(&quote!(new("ledger")).to_string()));
}

#[test]
fn a_registration_named_like_the_descriptor_is_rejected() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let error = expand(SpecArgs::<Reserved>::default(), item, &Paths::upwell())
        .expect_err("the name is taken");

    assert_eq!(
        error.to_string(),
        "`SPEC` is reserved for the spec's descriptor"
    );
}

#[test]
fn the_trait_points_at_the_descriptor_of_the_named_module() {
    let item = expanded(
        quote!(ops = ledger_ops),
        parse_quote!(
            trait LedgerApi {}
        ),
    )
    .expect("the spec expands");
    let text = item.to_token_stream().to_string();

    assert!(
        text.contains(&quote!(= &ledger_ops::SPEC;).to_string()),
        "{text}"
    );
}
