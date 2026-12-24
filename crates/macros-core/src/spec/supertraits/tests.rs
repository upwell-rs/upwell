use quote::quote;

use super::*;

#[test]
fn the_required_bounds_follow_the_traits_own() {
    let mut plain = parse_quote!(
        trait LedgerApi {}
    );
    let mut extended = parse_quote!(
        trait AdminApi: HealthApi {}
    );

    add_required(&mut plain);
    add_required(&mut extended);

    assert_eq!(
        plain.to_token_stream().to_string(),
        quote! {
            trait LedgerApi: ::core::marker::Sized + ::core::marker::Send + ::core::marker::Sync
                + 'static {}
        }
        .to_string()
    );
    assert_eq!(
        extended.to_token_stream().to_string(),
        quote! {
            trait AdminApi: HealthApi + ::core::marker::Sized + ::core::marker::Send
                + ::core::marker::Sync + 'static {}
        }
        .to_string()
    );
}

#[test]
fn extends_accepts_the_supertraits_as_written() {
    let item = parse_quote!(
        trait AdminApi: Clone + health::HealthApi + AuditApi {}
    );

    check_extends(
        &[parse_quote!(AuditApi), parse_quote!(health::HealthApi)],
        &item,
    )
    .expect("both paths are supertraits");
    check_extends(&[], &item).expect("a supertrait need not be a spec");
}

#[test]
fn extends_finds_a_supertrait_among_other_bounds() {
    let item = parse_quote!(
        trait AdminApi<'a>: From<u8> + Iterator<Item = u8> + ?Sized + 'a + HealthApi {}
    );

    check_extends(&[parse_quote!(HealthApi), parse_quote!(From<u8>)], &item)
        .expect("both paths are supertraits");
    check_extends(&[parse_quote!(From)], &item)
        .expect_err("the supertrait is written with its argument");
}

#[test]
fn extends_rejects_a_path_that_is_no_supertrait() {
    let item = parse_quote!(
        trait AdminApi: HealthApi {}
    );
    let error = check_extends(
        &[parse_quote!(HealthApi), parse_quote!(audit::AuditApi)],
        &item,
    )
    .expect_err("the second path is no supertrait");

    assert_eq!(
        error.to_string(),
        "`audit::AuditApi` is not a supertrait of `AdminApi`; `extends` lists supertraits as the \
         trait writes them"
    );
}
