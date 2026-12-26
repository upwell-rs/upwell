//! The lowering of an operation, an `async fn`, to a method that returns a `Send` future.

use quote::ToTokens;
use syn::ext::IdentExt as _;
use syn::spanned::Spanned as _;
use syn::visit_mut::{self, VisitMut};
use syn::{
    Attribute, ExprPath, FnArg, GenericParam, Ident, Pat, PatIdent, PatType, Path, QSelf, Receiver,
    ReturnType, Signature, TraitItemFn, Type, TypeImplTrait, TypePath, parse_quote_spanned,
};

use crate::attr::output_type;

use super::bridge::CALL_CONTEXT;
use super::operation::Lowered;
use super::{body, expectation};

#[cfg(test)]
mod tests;

/// The diagnostic for a type or const parameter of an operation, named or not.
const GENERIC_OPERATION: &str = "an operation cannot have type or const parameters";

/// The diagnostic for an `impl Trait` in the return type of an operation.
const IMPL_TRAIT_RETURN: &str = "an operation cannot return `impl Trait`";

/// The diagnostic for `Self` in a parameter type or the return type of an operation.
const SELF_TYPE: &str = "an operation's types are named outside the trait and cannot use `Self`; \
                         use a type parameter of the trait instead";

/// Lowers `method` from `async fn f(..) -> T` to `fn f(..) -> impl Future<Output = T> + Send`,
/// keeping a default body, and returns the names of its parameters and `T`.
///
/// The generated tokens carry the span of the `async` keyword, so a default body whose future is
/// not `Send` is reported at the method.
///
/// # Errors
///
/// When the method does not have the form of an operation: an `async fn` over `&self`, neither
/// `unsafe` nor with an ABI, with `name: Type` parameters and no type or const parameters, `impl
/// Trait` included, no `where` clause, no `impl Trait` in its return type and no `Self` in either.
/// Neither the method nor a parameter may carry `cfg_attr`, and a parameter may not carry `cfg`.
pub(super) fn lower_method(method: &mut TraitItemFn) -> syn::Result<Lowered> {
    let params = check_signature(&mut method.sig)?;
    let span = method
        .sig
        .asyncness
        .take()
        .ok_or_else(|| {
            syn::Error::new(
                method.sig.fn_token.span(),
                "an operation must be an `async fn`",
            )
        })?
        .span();
    let output = output_type(&method.sig.output);

    reject_cfg_attr(&method.attrs, "an operation")?;

    method.sig.output = parse_quote_spanned! {span=>
        -> impl ::core::future::Future<Output = #output> + ::core::marker::Send
    };

    if let Some(default) = &mut method.default {
        *default = body::async_fn_body(&method.sig, &output, default, span);
        expectation::strip_moved(&mut method.sig);
    }

    Ok(Lowered { params, output })
}

/// Rejects `cfg_attr` on `subject`, a method: it may expand to a `cfg`, which the items generated
/// for the method would not repeat.
pub(crate) fn reject_cfg_attr(attrs: &[Attribute], subject: &str) -> syn::Result<()> {
    let Some(attr) = attrs.iter().find(|attr| attr.path().is_ident("cfg_attr")) else {
        return Ok(());
    };

    Err(syn::Error::new_spanned(
        attr,
        format!("`cfg_attr` is not supported on {subject}; use `#[cfg(..)]`"),
    ))
}

/// Checks the qualifiers, the receiver, the generics, the parameters and the return type of an
/// operation, and returns the parameters' names. The signature is not changed.
fn check_signature(sig: &mut Signature) -> syn::Result<Vec<Ident>> {
    let generic = sig
        .generics
        .params
        .iter()
        .find(|param| !matches!(param, GenericParam::Lifetime(_)));

    if let Some(unsafety) = &sig.unsafety {
        return Err(syn::Error::new_spanned(
            unsafety,
            "an operation cannot be `unsafe`",
        ));
    }

    if let Some(abi) = &sig.abi {
        return Err(syn::Error::new_spanned(
            abi,
            "an operation cannot have an ABI",
        ));
    }

    if let Some(param) = generic {
        return Err(syn::Error::new_spanned(param, GENERIC_OPERATION));
    }

    if let Some(clause) = &sig.generics.where_clause {
        return Err(syn::Error::new_spanned(
            clause,
            "an operation cannot have a `where` clause",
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
        .iter_mut()
        .filter_map(|arg| match arg {
            FnArg::Receiver(receiver) => reject_conditional(&receiver.attrs).err().map(Err),
            FnArg::Typed(arg) => Some(check_parameter(arg)),
        })
        .collect::<syn::Result<Vec<_>>>()
        .and_then(|params| check_return_type(&mut sig.output).map(|()| params))
}

/// Checks the attributes and the type of a parameter, and returns its name.
fn check_parameter(arg: &mut PatType) -> syn::Result<Ident> {
    let mut finder = ForbiddenTypeFinder::new(GENERIC_OPERATION);

    reject_conditional(&arg.attrs)?;
    finder.visit_type_mut(&mut arg.ty);

    if let Some(error) = finder.error {
        return Err(error);
    }

    parameter_name(arg)
}

/// Rejects an `impl Trait` or `Self` in the return type: the protocol names the output type
/// outside the method.
fn check_return_type(output: &mut ReturnType) -> syn::Result<()> {
    let mut finder = ForbiddenTypeFinder::new(IMPL_TRAIT_RETURN);

    finder.visit_return_type_mut(output);

    finder.error.map_or(Ok(()), Err)
}

/// Rejects a parameter that may be compiled out: the items generated for the operation name
/// every parameter.
pub(crate) fn reject_conditional(attrs: &[Attribute]) -> syn::Result<()> {
    let Some(attr) = conditional_attr(attrs) else {
        return Ok(());
    };

    Err(syn::Error::new_spanned(
        attr,
        "an operation's parameter cannot be conditional",
    ))
}

/// The first of `attrs` that may compile out what it is on, `cfg` or `cfg_attr`.
pub(super) fn conditional_attr(attrs: &[Attribute]) -> Option<&Attribute> {
    attrs
        .iter()
        .find(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
}

/// Finds what a type of a signature cannot use, an `impl Trait`, reported with `impl_trait`, or
/// a path rooted at `Self`, and keeps the first one. It visits mutably because that is the `syn`
/// visitor this crate enables, and changes nothing.
struct ForbiddenTypeFinder {
    impl_trait: &'static str,
    error: Option<syn::Error>,
}

impl ForbiddenTypeFinder {
    /// A finder that has found nothing yet.
    fn new(impl_trait: &'static str) -> Self {
        Self {
            impl_trait,
            error: None,
        }
    }

    /// Records `message` at `tokens`, unless something was found before.
    fn report(&mut self, tokens: &impl ToTokens, message: &str) {
        self.error
            .get_or_insert_with(|| syn::Error::new_spanned(tokens, message));
    }
}

impl VisitMut for ForbiddenTypeFinder {
    fn visit_type_impl_trait_mut(&mut self, ty: &mut TypeImplTrait) {
        self.report(ty, self.impl_trait);
        visit_mut::visit_type_impl_trait_mut(self, ty);
    }

    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if is_self_rooted(ty.qself.as_ref(), &ty.path) {
            self.report(ty, SELF_TYPE);
        }

        visit_mut::visit_type_path_mut(self, ty);
    }

    fn visit_expr_path_mut(&mut self, expr: &mut ExprPath) {
        if is_self_rooted(expr.qself.as_ref(), &expr.path) {
            self.report(expr, SELF_TYPE);
        }

        visit_mut::visit_expr_path_mut(self, expr);
    }
}

/// Whether a path is `Self`, starts with it or is qualified by such a path, as in
/// `<Self as Trait>::Item`.
fn is_self_rooted(qself: Option<&QSelf>, path: &Path) -> bool {
    let Some(qself) = qself else {
        return path.leading_colon.is_none()
            && path
                .segments
                .first()
                .is_some_and(|first| first.ident == "Self");
    };

    matches!(
        qself.ty.as_ref(),
        Type::Path(ty) if is_self_rooted(ty.qself.as_ref(), &ty.path)
    )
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

    if ident.unraw() == CALL_CONTEXT {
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
