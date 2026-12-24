use quote::quote;
use syn::{Attribute, ItemStruct, parse_quote};

use super::*;
use crate::when::args;

fn when_attrs(item: &ItemStruct) -> Vec<&Attribute> {
    item.attrs
        .iter()
        .filter(|attr| attr.path().is_ident("when"))
        .collect()
}

#[test]
fn take_consumes_whens_and_leaves_the_lowered_marker() {
    let mut item: ItemStruct = parse_quote! {
        #[doc = "kept"]
        #[when(AuthConfig.audit)]
        #[upwell::when(resolve("x") == Some(1))]
        struct Gated;
    };

    let whens = take(&mut item.attrs).expect("both parse");

    assert_eq!(whens.len(), 2);
    assert_eq!(item.attrs.len(), 3, "attributes stay in place");

    for attr in item.attrs.iter().skip(1) {
        let syn::Meta::List(list) = &attr.meta else {
            panic!("the marker is a list attribute");
        };

        assert!(args::is_lowered_marker(&list.tokens));
    }

    assert!(
        take(&mut item.attrs)
            .expect("markers are skipped")
            .is_empty()
    );
    assert_eq!(
        when_attrs(&item).len(),
        1,
        "the unqualified marker keeps its path"
    );
}

#[test]
fn the_attribute_passes_lowered_items_through_and_rejects_the_rest() {
    let item = quote!(
        struct Gated;
    );

    let lowered = expand_attr(args::lowered_marker(), item.clone());
    let misplaced = expand_attr(quote!(true), item.clone());

    assert_eq!(lowered.to_string(), item.to_string());
    assert!(misplaced.to_string().contains("compile_error"));
    assert!(
        misplaced
            .to_string()
            .contains("must be placed below a component macro")
    );
}
