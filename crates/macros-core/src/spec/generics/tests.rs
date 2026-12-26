use syn::parse_quote;

use super::*;

/// The parameters of `item` as the items beside it repeat them, with the `where` clause, as text.
fn declared(mut item: ItemTrait) -> (String, String) {
    let generics = declare(&mut item).expect("the parameters are accepted");
    let clause = generics.where_clause.to_token_stream();

    (generics.to_token_stream().to_string(), clause.to_string())
}

/// The messages about the parameters of `item`.
fn rejections(mut item: ItemTrait) -> Vec<String> {
    declare(&mut item)
        .err()
        .expect("the parameters are rejected")
        .into_iter()
        .map(|error| error.to_string())
        .collect()
}

#[test]
fn a_trait_without_parameters_declares_none() {
    let declared = declared(parse_quote!(
        trait LedgerApi {}
    ));

    assert_eq!(declared, (String::new(), String::new()));
}

#[test]
fn attributes_and_what_names_self_stay_with_the_trait() {
    let mut item: ItemTrait = parse_quote!(
        trait Crud<#[allow(unused)] T: Clone + Into<Self>, K>
        where
            Self: AsRef<T>,
            K: Fn(Self) -> u8,
            T: Iterator<Item = K>,
        {
        }
    );
    let clause = item.generics.where_clause.to_token_stream().to_string();
    let (params, predicates) = declared(item.clone());

    declare(&mut item).expect("the parameters are accepted");

    assert_eq!(
        params,
        quote!(<
            T: Clone + ::core::marker::Send + 'static,
            K: ::core::marker::Send + 'static
        >)
        .to_string()
    );
    assert_eq!(predicates, quote!(where T: Iterator<Item = K>).to_string());
    assert_eq!(
        item.generics.where_clause.to_token_stream().to_string(),
        clause
    );
}

#[test]
fn every_parameter_that_cannot_be_one_is_reported() {
    assert_eq!(
        rejections(parse_quote!(
            trait Crud<
                'a,
                T = u8,
                #[cfg(unix)] K,
                #[cfg_attr(unix, x)] const M: u8,
                const N: u8 = 1,
            >
            {
            }
        )),
        [
            "a spec trait cannot have lifetime parameters, since the types of its operations are \
             `'static`",
            "a parameter of a spec trait cannot have a default, since the client has the \
             transport's parameter after it",
            "a parameter of a spec trait cannot be conditional",
            "a parameter of a spec trait cannot be conditional",
            "a parameter of a spec trait cannot have a default, since the client has the \
             transport's parameter after it",
        ]
    );
}

#[test]
fn a_generated_type_has_the_parameters_without_their_bounds() {
    let item: ItemTrait = parse_quote!(
        trait Crud<T: Clone, const N: usize, K>
        where
            K: Clone,
        {
        }
    );
    let generics = unbounded(&item.generics);

    assert!(generics.where_clause.is_none());
    assert_eq!(
        generics.to_token_stream().to_string(),
        quote!(<T: ?::core::marker::Sized, const N: usize, K: ?::core::marker::Sized>).to_string()
    );
    assert_eq!(
        phantom(&generics).to_string(),
        quote!(::core::marker::PhantomData<(fn() -> T, fn() -> K,)>).to_string()
    );
}
