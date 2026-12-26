//! What the protocol of a spec is told, and the spec without one.

use super::*;

#[test]
fn the_protocol_sees_the_trait_and_each_operation_once() {
    let item = expanded(
        quote!(default_codec = codecs::Json),
        parse_quote! {
            #[doc = " A ledger."]
            #[allow(unused)]
            trait LedgerApi {
                #[op] async fn check(&self);
                async fn local(&self);
                #[op] async fn record(&self);
            }
        },
    )
    .expect("the spec expands");
    let text = item.to_token_stream().to_string();
    let route = quote!(Route(
        1usize,
        stringify!(LedgerApi codecs::Json #[doc = " A ledger."])
    ));

    assert!(text.contains(&route.to_string()), "{text}");
}

#[test]
fn a_spec_without_a_protocol_does_not_expand() {
    let item = parse_quote!(
        trait LedgerApi {}
    );
    let error = expand(SpecArgs::<NoExt>::default(), item, &Paths::upwell())
        .expect_err("there is no protocol");

    assert_eq!(error.to_string(), "`#[spec]` needs a protocol");
}
