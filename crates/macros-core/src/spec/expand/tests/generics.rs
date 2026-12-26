//! A generic spec trait.

use super::*;

#[test]
fn the_trait_has_the_parameters_as_they_were_written() {
    let item = expanded(
        quote!(),
        parse_quote!(
            trait Crud<T, K: Clone, const N: usize> {}
        ),
    )
    .expect("the spec expands");

    assert_eq!(
        item.generics.to_token_stream().to_string(),
        quote!(<T, K: Clone, const N: usize>).to_string()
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
            impl<T: Clone> ::upwell::spec::Operation
                for crud::Record<T>
            where
                T: Sync,
                crud::Record<T>: 'static
        },
        quote! {
            impl<T: Clone, __UpwellTransport>
                ::upwell::spec::CallableWith<__UpwellTransport> for crud::Record<T>
            where
        },
        quote! {
            struct CrudClientAt<
                T: ?::core::marker::Sized,
                __UpwellInstance,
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
