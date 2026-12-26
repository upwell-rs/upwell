//! What a spec trait and its operations are lowered to, and which forms are refused.

use super::*;

#[test]
fn required_and_provided_operations_get_a_bridge() {
    let item = expanded(
        quote!(),
        parse_quote! {
            trait LedgerApi {
                #[op] async fn record(&self);
                async fn local(&self);
                #[op] async fn flush(&self) {}
            }
        },
    )
    .expect("the spec expands");

    assert_eq!(
        method_names(&item),
        [
            "record",
            "local",
            "flush",
            "__upwell_call_record",
            "__upwell_call_flush"
        ]
    );
}

#[test]
fn the_errors_of_all_operations_are_reported_together() {
    let error = expanded(
        quote!(),
        parse_quote! {
            trait LedgerApi {
                #[op] async fn record(&mut self);
                #[op] async fn balance(&self);
                #[op] async fn find<T>(&self, key: T);
            }
        },
    )
    .err()
    .expect("two operations are not valid");
    let messages: Vec<String> = error.into_iter().map(|error| error.to_string()).collect();

    assert_eq!(
        messages,
        [
            "an operation must take `&self`",
            "an operation cannot have type or const parameters"
        ]
    );
}

#[test]
fn a_generic_trait_is_rejected() {
    assert_eq!(
        rejection(
            quote!(),
            parse_quote!(
                trait LedgerApi<T> {}
            )
        ),
        "a spec trait cannot be generic"
    );
}

#[test]
fn both_halves_of_a_spec_are_gated_and_its_features_are_checked() {
    let item = parse_quote!(
        trait LedgerApi {
            #[op]
            async fn record(&self);
        }
    );
    let text = expansion(quote!(), item);

    for expected in [
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #[allow(deprecated)]
            const __UPWELL_ROUTES
        },
        quote! {
            #[cfg(feature = "server")]
            #[doc(hidden)]
            #[allow(
                deprecated,
                non_snake_case,
                unused_variables,
                clippy::all,
                clippy::pedantic
            )]
            fn __upwell_call_record
        },
        quote!(#[deny(unexpected_cfgs)]),
        quote!(#[cfg(feature = "client")] #[allow(deprecated)] #[allow(dead_code)] impl<C> LedgerApiClient<C>),
        quote!(#[cfg(feature = "client")] #[allow(deprecated)] impl<C> ::upwell::spec::CallableWith<C>),
        quote!(#[doc(hidden)] const __UPWELL_SPEC),
        quote! {
            #[doc(hidden)]
            const __UPWELL_SERVER: bool = ::core::cfg!(feature = "server");
        },
    ] {
        assert!(text.contains(&expected.to_string()), "{expected} in {text}");
    }
}
