//! A spec that extends another.

use super::*;

#[test]
fn extends_must_name_a_supertrait() {
    let error = rejection(
        quote!(extends(HealthApi)),
        parse_quote!(
            trait AdminApi {}
        ),
    );

    assert!(error.starts_with("`HealthApi` is not a supertrait of `AdminApi`"));
}

#[test]
fn an_extending_spec_reaches_the_client_it_extends() {
    let item = parse_quote!(
        trait AdminApi: health::HealthApi {}
    );
    let text = expansion(quote!(extends(health::HealthApi)), item);

    assert!(
        text.contains(
            &quote!(pub fn health_api(&self) -> health::HealthApiClient<__UpwellTransport, &__UpwellTransport>).to_string()
        ),
        "{text}"
    );
}

#[test]
fn a_generic_extended_spec_is_described_by_its_name_alone() {
    let item = parse_quote!(
        trait AdminApi: store::Crud<User> {}
    );
    let text = expansion(quote!(extends(store::Crud<User>)), item);

    assert!(
        text.contains(&quote!(.extends(&[store::Crud])).to_string()),
        "{text}"
    );
}
