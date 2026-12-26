//! A generic spec trait.

use super::*;

#[test]
fn the_type_parameters_of_the_trait_can_travel() {
    let item = expanded(
        quote!(),
        parse_quote!(
            trait Crud<T, K: Clone, const N: usize> {}
        ),
    )
    .expect("the spec expands");

    assert_eq!(
        item.generics.to_token_stream().to_string(),
        quote!(<
            T: ::core::marker::Send + 'static,
            K: Clone + ::core::marker::Send + 'static,
            const N: usize
        >)
        .to_string()
    );
}

#[test]
fn the_items_beside_the_trait_have_its_parameters() {
    let item = parse_quote! {
        trait Crud<T: Clone>
        where
            T: Sync,
            Self: Sized,
        {
            #[op]
            async fn record(&self, item: T);
        }
    };
    let text = expansion(quote!(), item);

    for expected in [
        quote! {
            impl<T: Clone + ::core::marker::Send + 'static> ::upwell::spec::Operation
                for crud::Record<T>
            where
                T: Sync
        },
        quote! {
            impl<T: Clone + ::core::marker::Send + 'static, __UpwellTransport>
                ::upwell::spec::CallableWith<__UpwellTransport> for crud::Record<T>
            where
        },
        quote! {
            struct CrudClient<
                T: ?::core::marker::Sized,
                __UpwellTransport,
                __UpwellHolder = __UpwellTransport
            >
        },
        quote! { <Self as Crud<T> >::record(self, item) },
        quote!(
            const Crud: &'static ::upwell::spec::SpecDescriptor = &crud::SPEC;
        ),
    ] {
        assert!(text.contains(&expected.to_string()), "{expected} in {text}");
    }
}
