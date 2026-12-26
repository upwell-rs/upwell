use quote::ToTokens as _;
use syn::{ItemTrait, parse_quote};

use super::*;
use crate::spec::extend::tests::claimed;

/// The definition of the marker `Create` of the conditional operation `create` of `item`.
fn create(item: &ItemTrait) -> syn::File {
    let op = claimed(
        parse_quote!(
            #[cfg(unix)]
            async fn create(&self);
        ),
        |op| op,
    );
    let marker = parse_quote!(Create);

    syn::parse2(definition(
        &op,
        &marker,
        &item.ident,
        &item.generics,
        &item.vis,
    ))
    .expect("the definition parses")
}

#[test]
fn a_marker_without_parameters_derives_its_impls() {
    let file = create(&parse_quote!(
        pub trait LedgerApi {}
    ));

    assert_eq!(
        file.to_token_stream().to_string(),
        quote! {
            #[cfg(unix)]
            #[doc = " The `create` operation of `LedgerApi`."]
            #[derive(
                ::core::clone::Clone,
                ::core::marker::Copy,
                ::core::fmt::Debug,
                ::core::default::Default,
            )]
            #[allow(dead_code)]
            pub struct Create;
        }
        .to_string()
    );
}

#[test]
fn a_marker_with_parameters_has_impls_without_bounds_and_with_the_conditions() {
    let file = create(&parse_quote!(
        pub trait Crud<T: Clone, const N: usize> {}
    ));
    let text = file.to_token_stream().to_string();
    let definition = quote! {
        #[cfg(unix)]
        #[doc = " The `create` operation of `Crud`."]
        #[allow(dead_code)]
        pub struct Create<T: ?::core::marker::Sized, const N: usize>(
            ::core::marker::PhantomData<(fn() -> T,)>
        );
    };

    assert!(text.starts_with(&definition.to_string()), "{text}");
    assert_eq!(file.items.len(), 5);

    for name in [
        quote!(::core::clone::Clone),
        quote!(::core::marker::Copy),
        quote!(::core::fmt::Debug),
        quote!(::core::default::Default),
    ] {
        let header = quote! {
            #[cfg(unix)]
            impl<T: ?::core::marker::Sized, const N: usize> #name for self::Create<T, N>
        };

        assert!(text.contains(&header.to_string()), "{header} in {text}");
    }
}
