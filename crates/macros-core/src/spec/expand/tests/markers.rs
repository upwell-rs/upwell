//! Which methods of a spec trait are operations.

use super::*;

#[test]
fn a_method_without_a_marker_is_neither_offered_nor_changed() {
    let free: [TraitItemFn; 5] = [
        parse_quote!(
            async fn local(&mut self, (a, b): (u8, u8)) -> u8 {
                a + b
            }
        ),
        parse_quote!(
            fn limit(&self) -> u32;
        ),
        parse_quote!(
            #[http::get]
            fn find<T: Clone>(&self, key: impl Into<T>) -> Self;
        ),
        parse_quote!(
            #[cfg_attr(unix, op)]
            fn open(name: &str) -> u32;
        ),
        parse_quote!(
            #[inline]
            unsafe fn raw(self: Box<Self>)
            where
                Self: Sized,
            {
            }
        ),
    ];
    let item = expanded(
        quote!(),
        parse_quote!(trait LedgerApi { #(#free)* #[op] async fn record(&self); }),
    )
    .expect("the protocol is offered the marked method alone");
    let emitted: Vec<String> = item
        .items
        .iter()
        .map(|item| item.to_token_stream().to_string())
        .collect();

    for method in free {
        assert!(
            emitted.contains(&method.to_token_stream().to_string()),
            "{}",
            method.sig.ident
        );
    }
}

#[test]
fn any_marker_of_the_protocol_makes_an_operation() {
    let item = expanded(
        quote!(),
        parse_quote! {
            trait LedgerApi {
                #[get("/balance")] async fn balance(&self);
                #[op] async fn record(&self);
                #[op] #[get("/both")] async fn both(&self);
            }
        },
    )
    .expect("the spec expands");

    assert_eq!(
        method_names(&item)[3..],
        [
            "__upwell_call_balance",
            "__upwell_call_record",
            "__upwell_call_both"
        ]
    );
}

#[test]
fn a_marked_method_that_is_no_async_fn_is_an_error() {
    let error = rejection(
        quote!(),
        parse_quote!(
            trait LedgerApi {
                #[op]
                fn limit(&self) -> u32;
            }
        ),
    );

    assert_eq!(error, "an operation must be an `async fn`");
}
