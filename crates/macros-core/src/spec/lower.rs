//! The lowering of a claimed `async fn` to a method that returns a `Send` future.

use quote::ToTokens;
use syn::spanned::Spanned as _;
use syn::{
    FnArg, GenericParam, Ident, Pat, PatIdent, PatType, Receiver, ReturnType, Signature,
    TraitItemFn, Type, parse_quote, parse_quote_spanned,
};

use super::bridge::CALL_CONTEXT;

#[cfg(test)]
mod tests;

/// Lowers `method` from `async fn f(..) -> T` to `fn f(..) -> impl Future<Output = T> + Send`,
/// keeping a default body, and returns the names of its parameters.
///
/// The generated tokens carry the span of the `async` keyword, so a default body whose future is
/// not `Send` is reported at the method.
///
/// # Errors
///
/// When the method does not have the form of an operation: an `async fn` over `&self` with
/// `name: Type` parameters and no type or const parameters.
pub(super) fn lower_method(method: &mut TraitItemFn) -> syn::Result<Vec<Ident>> {
    let params = check_signature(&method.sig)?;
    let Some(asyncness) = method.sig.asyncness.take() else {
        return Err(syn::Error::new(
            method.sig.fn_token.span(),
            "an operation must be an `async fn`",
        ));
    };
    let span = asyncness.span();
    let output: Type = match &method.sig.output {
        ReturnType::Default => parse_quote!(()),
        ReturnType::Type(_, output) => parse_quote!(#output),
    };

    method.sig.output = parse_quote_spanned! {span=>
        -> impl ::core::future::Future<Output = #output> + ::core::marker::Send
    };
    method.default = method
        .default
        .take()
        .map(|body| parse_quote_spanned!(span=> { async move #body }));

    Ok(params)
}

/// Checks the receiver, the generics and the parameters of an operation, and returns the
/// parameters' names.
fn check_signature(sig: &Signature) -> syn::Result<Vec<Ident>> {
    let generic = sig
        .generics
        .params
        .iter()
        .find(|param| !matches!(param, GenericParam::Lifetime(_)));

    if let Some(param) = generic {
        return Err(syn::Error::new_spanned(
            param,
            "an operation cannot have type or const parameters",
        ));
    }

    if !sig.receiver().is_some_and(is_shared_self) {
        return Err(syn::Error::new_spanned(
            sig.receiver()
                .map_or_else(|| sig.ident.to_token_stream(), ToTokens::to_token_stream),
            "an operation must take `&self`",
        ));
    }

    sig.inputs
        .iter()
        .filter_map(|arg| match arg {
            FnArg::Receiver(_) => None,
            FnArg::Typed(arg) => Some(parameter_name(arg)),
        })
        .collect()
}

/// Whether `receiver` is written `&self`, with or without a lifetime.
fn is_shared_self(receiver: &Receiver) -> bool {
    receiver.reference.is_some() && receiver.mutability.is_none() && receiver.colon_token.is_none()
}

/// The name of a `name: Type` parameter.
fn parameter_name(arg: &PatType) -> syn::Result<Ident> {
    let Pat::Ident(PatIdent {
        by_ref: None,
        mutability: None,
        subpat: None,
        ident,
        ..
    }) = arg.pat.as_ref()
    else {
        return Err(syn::Error::new_spanned(
            &arg.pat,
            "a parameter of an operation must have the form `name: Type`",
        ));
    };

    if ident == CALL_CONTEXT {
        return Err(syn::Error::new_spanned(
            ident,
            format!(
                "a parameter of an operation cannot be named `{CALL_CONTEXT}`, which is the \
                 call context"
            ),
        ));
    }

    Ok(ident.clone())
}
