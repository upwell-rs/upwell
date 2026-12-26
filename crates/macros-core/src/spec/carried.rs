//! The checks that what an operation carries can travel, for the parameters of a generic spec.
//!
//! The trait has the bounds the user wrote and no others, so a parameter may lack one that a value
//! of an operation needs. The compiler alone would report that inside the generated futures and
//! impls. Each check asks it the same question earlier, at the parameter, with a message that
//! says what to add. The type system answers it, so a bound counts wherever it comes from.

use std::collections::HashSet;

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::ext::IdentExt as _;
use syn::{Attribute, Generics, Ident, Type, TypeParam, parse_quote};

use crate::source::respan;

use super::SpecContext;
use super::generics::names;
use super::operation::ClaimedOp;

#[cfg(test)]
mod tests;

/// A type whose values an operation carries.
struct Carried<'a> {
    op: &'a ClaimedOp,
    ty: &'a Type,
}

impl Carried<'_> {
    /// Whether the type is the parameter `param` itself.
    fn is(&self, param: &Ident) -> bool {
        matches!(self.ty, Type::Path(ty) if ty.path.is_ident(param))
    }

    /// Whether the type is an associated type of `param`, such as `T::Id`.
    fn is_item_of(&self, param: &Ident) -> bool {
        let Type::Path(ty) = self.ty else {
            return false;
        };

        match &ty.qself {
            Some(qself) => names(qself.ty.to_token_stream(), param),

            None => ty
                .path
                .segments
                .first()
                .is_some_and(|first| first.ident == *param),
        }
    }

    /// The type and the conditions of the operation as text: two of the same need one check.
    fn key(&self) -> (String, String) {
        let cfgs = &self.op.cfgs;

        (
            self.ty.to_token_stream().to_string(),
            quote!(#(#cfgs)*).to_string(),
        )
    }
}

/// The checks for the operations `ops` of the spec that `cx` describes. They are emitted beside the
/// trait and repeat its `#[cfg]` attributes `spec_cfgs`. There is none for a parameter that no
/// operation carries.
pub(super) fn checks(ops: &[ClaimedOp], spec_cfgs: &[Attribute], cx: &SpecContext) -> TokenStream {
    let carried: Vec<Carried<'_>> = ops
        .iter()
        .flat_map(|op| {
            let types = &op.op.types;

            [&types.input, &types.output, &types.error]
                .into_iter()
                .flat_map(parts)
                .map(move |ty| Carried { op, ty })
        })
        .collect();
    let checks = cx
        .generics()
        .type_params()
        .map(|param| param_checks(&carried, &param.ident, spec_cfgs, cx));

    quote!(#(#checks)*)
}

/// The checks of the types of `carried` that name the parameter `param`, each once.
///
/// When an operation without a condition carries the parameter itself, that is checked first, and
/// the other types are checked as if it held, so that one forgotten bound is one error.
fn param_checks(
    carried: &[Carried<'_>],
    param: &Ident,
    spec_cfgs: &[Attribute],
    cx: &SpecContext,
) -> TokenStream {
    let mut seen = HashSet::new();
    let generics = others_can_travel(cx.generics(), param);
    let itself = carried
        .iter()
        .find(|carried| carried.is(param) && carried.op.cfgs.is_empty());
    let assumed = match itself {
        Some(_) => all_can_travel(generics.clone()),
        None => generics.clone(),
    };
    let first = itself.map(|carried| check(carried, param, &generics, spec_cfgs, cx));
    let others = carried
        .iter()
        .filter(|carried| itself.is_none() || !carried.is(param))
        .filter(|carried| names(carried.ty.to_token_stream(), param))
        .filter(|carried| seen.insert(carried.key()))
        .map(|carried| check(carried, param, &assumed, spec_cfgs, cx));

    quote!(#first #(#others)*)
}

/// The types that `ty` is made of, without the tuples and arrays, which can travel exactly when
/// their elements can.
fn parts(ty: &Type) -> Vec<&Type> {
    match ty {
        Type::Tuple(tuple) => tuple.elems.iter().flat_map(parts).collect(),
        Type::Array(array) => parts(&array.elem),
        Type::Paren(paren) => parts(&paren.elem),
        Type::Group(group) => parts(&group.elem),
        _ => vec![ty],
    }
}

/// The check that the type `carried` can travel, reported at the parameter `param`, for the
/// parameters `generics` of the trait with what the check takes for granted.
///
/// The hidden trait holds for every `Send + 'static` type, and `do_not_recommend` keeps the compiler
/// from looking through that impl, so it reports the message of the trait and not that of `Send`. Its
/// name reads as the bound, since the compiler may suggest it. A missing `'static` is not a missing
/// impl: the compiler reports it in its own words, at the same place. The type stands in a
/// signature, since those are checked before the bodies.
fn check(
    carried: &Carried<'_>,
    param: &Ident,
    generics: &Generics,
    spec_cfgs: &[Attribute],
    cx: &SpecContext,
) -> TokenStream {
    let cfgs = spec_cfgs.iter().chain(&carried.op.cfgs);
    let ty = respan(carried.ty.to_token_stream(), param.span());
    let message = format!(
        "`{{Self}}` is carried by the operation `{}` of the spec `{}`, so it must be \
         `Send + 'static`",
        carried.op.name(),
        cx.trait_ident.unraw(),
    );
    let note = if carried.is(param) || carried.is_item_of(param) {
        "write `{Self}: Send + 'static` on the trait".to_owned()
    } else {
        format!(
            "write bounds on the trait that make it so, usually `{param}: Send + 'static`, and \
             `{param}: Sync` too for a value that is shared, as in an `Arc`"
        )
    };
    let bound = format_ident!("__UpwellSendStatic");
    let holder = format_ident!("__UpwellCarries");
    let value = format_ident!("__UpwellValue");
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let argument = respan(quote!(_: #holder<#ty>), param.span());
    let signature = signature(generics, &argument);

    quote! {
        #(#cfgs)*
        #[allow(dead_code, deprecated, clippy::multiple_bound_locations)]
        const _: () = {
            #[diagnostic::on_unimplemented(
                message = #message,
                label = "`{Self}` is not known to be `Send`",
                note = #note
            )]
            trait #bound {}

            #[diagnostic::do_not_recommend]
            impl<#value: ?::core::marker::Sized + ::core::marker::Send + 'static> #bound for #value {}

            struct #holder<#value: ?::core::marker::Sized + #bound>(
                ::core::marker::PhantomData<#value>,
            );

            fn check #impl_generics #signature #where_clause {}
        };
    }
}

/// `generics` where every type parameter but `param` is `Send + 'static`, so that a type which names
/// several is reported at the one that lacks a bound. The name of `param` gets the call-site
/// span: the compiler then does not suggest the hidden trait for a parameter without bounds.
fn others_can_travel(generics: &Generics, param: &Ident) -> Generics {
    let mut generics = generics.clone();

    for declared in generics.type_params_mut() {
        if declared.ident == *param {
            declared.ident.set_span(Span::call_site());
        } else {
            can_travel(declared);
        }
    }

    generics
}

/// `generics` where every type parameter is `Send + 'static`.
fn all_can_travel(mut generics: Generics) -> Generics {
    generics.type_params_mut().for_each(can_travel);

    generics
}

/// Gives the parameter `param` the bounds `Send + 'static`.
fn can_travel(param: &mut TypeParam) {
    param.colon_token.get_or_insert_default();
    param.bounds.push(parse_quote!(::core::marker::Send));
    param.bounds.push(parse_quote!('static));
}

/// The parameters of the check, `argument`, in parentheses that stand where the parameters of the
/// trait end. For a trait without a `where` clause the compiler suggests one after them.
fn signature(generics: &Generics, argument: &TokenStream) -> TokenStream {
    let end = generics
        .gt_token
        .as_ref()
        .map_or_else(Span::call_site, |token| {
            Span::call_site().located_at(token.span)
        });

    quote_spanned!(end=> (#argument))
}
