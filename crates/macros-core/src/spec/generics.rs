//! The generic parameters of a spec trait: what the trait gains on them, and how the items beside
//! the trait repeat them.

use std::mem;

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{
    ConstParam, GenericParam, Generics, Ident, ItemTrait, TypeParam, TypeParamBound,
    parse_quote_spanned,
};

use crate::errors::combine_errors;

#[cfg(test)]
mod tests;

/// Adds to every type parameter of `item` the bounds that a value of an operation needs to travel,
/// `Send + 'static`, and returns the parameters as the items beside the trait repeat them.
///
/// Those have the bounds and the `where` clause of the trait, but for the bounds and predicates that
/// name `Self`: beside the trait it is another type. They have no attributes, which are about the
/// parameters of the trait.
///
/// # Errors
///
/// When a parameter is a lifetime, has a default or is conditional.
pub(super) fn declare(item: &mut ItemTrait) -> syn::Result<Generics> {
    let errors = item.generics.params.iter().filter_map(rejection);

    if let Some(error) = combine_errors(errors) {
        return Err(error);
    }

    for param in item.generics.type_params_mut() {
        let span = Span::call_site().located_at(param.ident.span());
        let required: [TypeParamBound; 2] = [
            parse_quote_spanned!(span=> ::core::marker::Send),
            parse_quote_spanned!(span=> 'static),
        ];

        param.colon_token.get_or_insert_default();
        param.bounds.extend(required);
    }

    let mut generics = without_self(item.generics.clone());

    for param in &mut generics.params {
        if let GenericParam::Type(TypeParam { attrs, .. })
        | GenericParam::Const(ConstParam { attrs, .. }) = param
        {
            attrs.clear();
        }
    }

    Ok(generics)
}

/// Why `param` cannot be a parameter of a spec trait, if it cannot.
fn rejection(param: &GenericParam) -> Option<syn::Error> {
    let (attrs, default) = match param {
        GenericParam::Lifetime(lifetime) => {
            return Some(syn::Error::new_spanned(
                lifetime,
                "a spec trait cannot have lifetime parameters, since the types of its operations \
                 are `'static`",
            ));
        }
        GenericParam::Type(param) => (
            &param.attrs,
            param.default.as_ref().map(ToTokens::to_token_stream),
        ),
        GenericParam::Const(param) => (
            &param.attrs,
            param.default.as_ref().map(ToTokens::to_token_stream),
        ),
    };
    let conditional = attrs
        .iter()
        .find(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"));

    if let Some(attr) = conditional {
        return Some(syn::Error::new_spanned(
            attr,
            "a parameter of a spec trait cannot be conditional",
        ));
    }

    default.map(|default| {
        syn::Error::new_spanned(
            default,
            "a parameter of a spec trait cannot have a default, since the client has the \
             transport's parameter after it",
        )
    })
}

/// `generics` without the bounds and the predicates that name `Self`.
fn without_self(mut generics: Generics) -> Generics {
    for param in generics.type_params_mut() {
        param.bounds = mem::take(&mut param.bounds)
            .into_iter()
            .filter(|bound| !names_self(bound.to_token_stream()))
            .collect();
    }

    if let Some(clause) = &mut generics.where_clause {
        clause.predicates = mem::take(&mut clause.predicates)
            .into_iter()
            .filter(|predicate| !names_self(predicate.to_token_stream()))
            .collect();
    }

    generics
}

/// Whether `Self` is in `tokens`, also inside groups.
fn names_self(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == "Self",
        TokenTree::Group(group) => names_self(group.stream()),
        _ => false,
    })
}

/// `generics` without any bound, also the implied one that a type has a size. A generated type asks
/// nothing of the parameters, and its module could not name the bounds.
pub(super) fn unbounded(generics: &Generics) -> Generics {
    let mut generics = generics.clone();

    for param in generics.type_params_mut() {
        param.bounds = parse_quote_spanned!(Span::call_site()=> ?::core::marker::Sized);
    }

    generics.where_clause = None;

    generics
}

/// The type of a field that uses every type parameter of `generics` and holds no value of one, so
/// that the type with the field is `Send` and `Sync` whatever they are.
pub(super) fn phantom(generics: &Generics) -> TokenStream {
    let params = generics
        .type_params()
        .map(|param| -> &Ident { &param.ident });

    quote!(::core::marker::PhantomData<(#(fn() -> #params,)*)>)
}
