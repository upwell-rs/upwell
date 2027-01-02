//! The generic parameters of a spec trait, and how the items beside the trait repeat them.

use std::mem;

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::punctuated::Punctuated;
use syn::{
    ConstParam, GenericParam, Generics, Ident, PredicateType, Token, Type, TypeParam,
    TypeParamBound, WherePredicate, parse_quote, parse_quote_spanned,
};

use crate::errors::combine_errors;

use super::lower::conditional_attr;

#[cfg(test)]
mod tests;

/// The bounds of a parameter or a predicate.
type Bounds = Punctuated<TypeParamBound, Token![+]>;

/// The parameters `generics` of a spec trait as the items beside the trait repeat them.
///
/// They have the bounds and the `where` clause of the trait and no others, but for the bounds and
/// predicates that name `Self`: beside the trait it is another type. They have no attributes, which
/// are about the parameters of the trait.
///
/// # Errors
///
/// When a parameter is a lifetime, has a default or is conditional.
pub(super) fn declare(generics: &Generics) -> syn::Result<Generics> {
    let errors = generics.params.iter().filter_map(rejection);

    if let Some(error) = combine_errors(errors) {
        return Err(error);
    }

    let mut generics = without_self(generics.clone());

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

    if let Some(attr) = conditional_attr(attrs) {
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

/// `generics` without the bounds that name `Self`, the predicates about it and those left without a
/// bound.
fn without_self(mut generics: Generics) -> Generics {
    for param in generics.type_params_mut() {
        param.bounds = bounds_without_self(&mut param.bounds);
    }

    if let Some(clause) = &mut generics.where_clause {
        clause.predicates = mem::take(&mut clause.predicates)
            .into_iter()
            .filter_map(predicate_without_self)
            .collect();
    }

    generics
}

/// `predicate` without the bounds that name `Self`, or `None` if it is about `Self` or has no other.
fn predicate_without_self(mut predicate: WherePredicate) -> Option<WherePredicate> {
    if let WherePredicate::Type(PredicateType {
        bounded_ty, bounds, ..
    }) = &mut predicate
        && !names_self(bounded_ty.to_token_stream())
        && names_self(bounds.to_token_stream())
    {
        *bounds = bounds_without_self(bounds);

        return (!bounds.is_empty()).then_some(predicate);
    }

    (!names_self(predicate.to_token_stream())).then_some(predicate)
}

/// The bounds of `bounds` that do not name `Self`.
fn bounds_without_self(bounds: &mut Bounds) -> Bounds {
    mem::take(bounds)
        .into_iter()
        .filter(|bound| !names_self(bound.to_token_stream()))
        .collect()
}

/// Whether `Self` is in `tokens`, also inside groups.
pub(super) fn names_self(tokens: TokenStream) -> bool {
    names(tokens, "Self")
}

/// Whether the identifier `name` is in `tokens`, also inside groups.
pub(super) fn names<N>(tokens: TokenStream, name: &N) -> bool
where
    N: ?Sized,
    Ident: PartialEq<N>,
{
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == *name,
        TokenTree::Group(group) => names(group.stream(), name),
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

/// `generics` as a type alias declares them, which has no bounds.
pub(super) fn without_bounds(generics: &Generics) -> Generics {
    let mut generics = generics.clone();

    for param in generics.type_params_mut() {
        param.colon_token = None;
        param.bounds.clear();
    }

    generics.where_clause = None;

    generics
}

/// The names of the type and const parameters of `generics`, which are also the arguments that stand
/// for them.
pub(super) fn parameter_names(generics: &Generics) -> impl Iterator<Item = &Ident> {
    generics.params.iter().filter_map(|param| match param {
        GenericParam::Type(param) => Some(&param.ident),
        GenericParam::Const(param) => Some(&param.ident),
        GenericParam::Lifetime(_) => None,
    })
}

/// `generics` for an impl of `Operation`, which is `'static`, on `marker`, a type with these
/// parameters. A parameter that no operation uses may have no such bound, so the impl asks for it.
pub(super) fn with_static(generics: &Generics, marker: &Type) -> Generics {
    let mut generics = generics.clone();

    if generics.type_params().next().is_some() {
        generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(#marker: 'static));
    }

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
