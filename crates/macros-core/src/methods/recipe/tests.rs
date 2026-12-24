//! Tests for recognizing the self type in a recipe's `Previous<..>` parameter.

use proc_macro2::Span;
use syn::token::Group;
use syn::{GenericArgument, Ident, PathArguments, Type, TypeGroup, parse_quote};

use super::is_previous_of_self;

/// `ty` inside an invisible group, as a `$t:ty` macro fragment arrives.
fn grouped(ty: Type) -> Type {
    Type::Group(TypeGroup {
        group_token: Group::default(),
        elem: Box::new(ty),
    })
}

/// `Previous<argument>`, keeping `argument` exactly as built.
fn previous(argument: Type) -> Type {
    let mut ty: Type = parse_quote!(Previous<Placeholder>);

    if let Type::Path(path) = &mut ty
        && let Some(segment) = path.path.segments.last_mut()
        && let PathArguments::AngleBracketed(arguments) = &mut segment.arguments
    {
        arguments.args = [GenericArgument::Type(argument)].into_iter().collect();
    }

    ty
}

#[test]
fn a_grouped_self_type_argument_is_accepted() {
    let self_ident = Ident::new("Greeter", Span::call_site());

    let by_name = previous(grouped(parse_quote!(Greeter)));
    let by_self = previous(grouped(parse_quote!(Self)));

    assert!(is_previous_of_self(&by_name, &self_ident));
    assert!(is_previous_of_self(&by_self, &self_ident));
    assert!(is_previous_of_self(&grouped(by_name), &self_ident));
}

#[test]
fn a_grouped_other_type_argument_is_refused() {
    let self_ident = Ident::new("Greeter", Span::call_site());

    let other = previous(grouped(parse_quote!(Other)));

    assert!(!is_previous_of_self(&other, &self_ident));
}
