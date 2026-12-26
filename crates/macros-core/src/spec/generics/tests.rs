use syn::{ItemTrait, parse_quote};

use super::*;

/// The message about a parameter with a default.
const DEFAULTED: &str = "a parameter of a spec trait cannot have a default, since the client has \
                         the transport's parameter after it";

/// The message about a conditional parameter.
const CONDITIONAL: &str = "a parameter of a spec trait cannot be conditional";

/// The parameters of `item` as the items beside it repeat them, with the `where` clause, as text.
fn declared(item: &ItemTrait) -> (String, String) {
    let generics = declare(&item.generics).expect("the parameters are accepted");
    let clause = generics.where_clause.to_token_stream();

    (generics.to_token_stream().to_string(), clause.to_string())
}

/// The messages about the parameters of `item`.
fn rejections(item: &ItemTrait) -> Vec<String> {
    declare(&item.generics)
        .err()
        .expect("the parameters are rejected")
        .into_iter()
        .map(|error| error.to_string())
        .collect()
}

#[test]
fn a_trait_without_parameters_declares_none() {
    let declared = declared(&parse_quote!(
        trait LedgerApi {}
    ));

    assert_eq!(declared, (String::new(), String::new()));
}

#[test]
fn attributes_and_what_names_self_stay_with_the_trait() {
    let item: ItemTrait = parse_quote!(
        trait Crud<#[allow(unused)] T: Clone + Into<Self>, K>
        where
            Self: AsRef<T>,
            K: Fn(Self) -> u8,
            K: Into<Self> + Send + 'static,
            T: Iterator<Item = K>,
        {
        }
    );
    let (params, predicates) = declared(&item);

    assert_eq!(params, quote!(<T: Clone, K>).to_string());
    assert_eq!(
        predicates,
        quote!(where K: Send + 'static, T: Iterator<Item = K>).to_string()
    );
}

#[test]
fn every_parameter_that_cannot_be_one_is_reported() {
    assert_eq!(
        rejections(&parse_quote!(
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
            DEFAULTED,
            CONDITIONAL,
            CONDITIONAL,
            DEFAULTED,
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

#[test]
fn an_impl_of_operation_asks_that_its_marker_is_static() {
    let marker = parse_quote!(crud::Create<T>);
    let clause = |generics: Generics| {
        with_static(&generics, &marker)
            .where_clause
            .to_token_stream()
            .to_string()
    };

    assert_eq!(
        clause(parse_quote!(<T: Clone>)),
        quote!(where crud::Create<T>: 'static).to_string()
    );
    assert_eq!(clause(parse_quote!(<const N: usize>)), "");
}
