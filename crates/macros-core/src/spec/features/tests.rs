use quote::{ToTokens as _, format_ident, quote};
use syn::parse_quote;

use super::*;

#[test]
fn a_gate_names_its_feature() {
    let span = Span::call_site();

    assert_eq!(
        SpecFeature::Server.gate(span).to_token_stream().to_string(),
        quote!(#[cfg(feature = "server")]).to_string()
    );
    assert_eq!(
        SpecFeature::Client.gate(span).to_token_stream().to_string(),
        quote!(#[cfg(feature = "client")]).to_string()
    );
}

#[test]
fn a_feature_is_read_where_the_spec_is_written() {
    assert_eq!(
        SpecFeature::Server
            .enabled(Span::call_site())
            .to_token_stream()
            .to_string(),
        quote!(::core::cfg!(feature = "server")).to_string()
    );
}

#[test]
fn the_check_denies_an_undeclared_feature() {
    let check = declaration_check(
        &format_ident!("LedgerApi"),
        &[SpecFeature::Server, SpecFeature::Client],
        &[parse_quote!(#[cfg(unix)])],
    );

    assert_eq!(
        check.to_string(),
        quote! {
            #[cfg(unix)]
            #[deny(unexpected_cfgs)]
            const _: () = {
                #[cfg(feature = "server")]
                const _: () = ();
                #[cfg(feature = "client")]
                const _: () = ();
            };
        }
        .to_string()
    );
}

#[test]
fn the_check_points_at_the_trait() {
    let trait_ident: Ident = syn::parse_str("LedgerApi").expect("an identifier");
    let expected = format!("{:?}", trait_ident.span());
    let spans: Vec<String> = declaration_check(&trait_ident, &[SpecFeature::Client], &[])
        .into_iter()
        .map(|token| format!("{:?}", token.span()))
        .collect();

    assert!(spans.iter().all(|span| *span == expected), "{spans:?}");
}
