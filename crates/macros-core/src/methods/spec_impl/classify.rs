//! Telling the context parameters of a trait impl's methods from the parameters of the spec.

use quote::ToTokens as _;
use syn::ext::IdentExt as _;
use syn::visit_mut::{self, VisitMut};
use syn::{
    Expr, File, FnArg, ImplItem, ImplItemFn, ItemImpl, Pat, PatIdent, PatType, Signature, Type,
};

use crate::paths::Paths;
use crate::spec::{reject_cfg_attr, reject_conditional};

use super::{ContextParam, ParseSpecImpl};

#[cfg(test)]
mod tests;

/// What the protocol said about the parameters of a block.
#[derive(Default)]
pub(super) struct Classified {
    /// One element per item of the block, in order: `Some` for a method with context parameters.
    pub(super) methods: Vec<Option<ContextMethod>>,
    /// Every misuse of a context parameter.
    pub(super) errors: Vec<syn::Error>,
}

/// The parameters of a method that has context parameters.
pub(super) struct ContextMethod {
    /// The types of the spec's parameters, in order.
    pub(super) spec: Vec<Type>,
    /// The context parameters, in order.
    pub(super) context: Vec<ResolvedParam>,
}

/// A context parameter whose tokens parse.
pub(super) struct ResolvedParam {
    /// The parameter, without the protocol's marker attributes.
    pub(super) arg: PatType,
    /// The names its pattern binds, or the pattern itself if it binds none.
    pub(super) names: Vec<String>,
    /// Resolves the value from the call context.
    pub(super) from_call: Expr,
    /// Resolves the value from the ambient invocation, as a `Result`.
    pub(super) from_ambient: Expr,
    /// The items that assert that the value can be provided.
    pub(super) assertion: File,
}

/// An item of an impl block, borrowed in either way, that may be a method.
pub(super) trait ImplMember {
    /// The method, borrowed as the item was.
    type Method;

    /// The method the item is, if it is one.
    fn into_method(self) -> Option<Self::Method>;
}

impl<'a> ImplMember for &'a ImplItem {
    type Method = &'a ImplItemFn;

    fn into_method(self) -> Option<Self::Method> {
        match self {
            ImplItem::Fn(method) => Some(method),
            _ => None,
        }
    }
}

impl<'a> ImplMember for &'a mut ImplItem {
    type Method = &'a mut ImplItemFn;

    fn into_method(self) -> Option<Self::Method> {
        match self {
            ImplItem::Fn(method) => Some(method),
            _ => None,
        }
    }
}

/// The methods among `items` that `methods`, which has one element per item, describes: those with
/// context parameters, each with its description.
pub(super) fn context_methods<I: ImplMember, P>(
    items: impl IntoIterator<Item = I>,
    methods: impl IntoIterator<Item = Option<P>>,
) -> impl Iterator<Item = (I::Method, P)> {
    items
        .into_iter()
        .zip(methods)
        .filter_map(|(item, params)| item.into_method().zip(params))
}

/// Asks the protocol `ext` for every parameter of every method of `item` whether it is a context
/// parameter, and checks the methods that have one.
pub(super) fn classify<Ext>(ext: &mut Ext, item: &ItemImpl, paths: &Paths) -> Classified
where
    Ext: ParseSpecImpl,
{
    let mut errors = Vec::new();
    let methods = item
        .items
        .iter()
        .map(|item| match item {
            ImplItem::Fn(method) => context_method(ext, method, &mut errors, paths),
            _ => None,
        })
        .collect();

    Classified { methods, errors }
}

/// The parameters of `method` if it has a context parameter, or `None`. What is wrong with such a
/// method is added to `errors`.
///
/// A parameter that the protocol rejects counts as a context parameter.
fn context_method<Ext>(
    ext: &mut Ext,
    method: &ImplItemFn,
    errors: &mut Vec<syn::Error>,
    paths: &Paths,
) -> Option<ContextMethod>
where
    Ext: ParseSpecImpl,
{
    let mut spec = Vec::new();
    let mut context = Vec::new();
    let mut trailing = Vec::new();
    let mut misplaced = Vec::new();
    let mut rejected = Vec::new();

    for arg in typed_params(&method.sig) {
        match context_param(ext, arg, paths) {
            Ok(Some(param)) => {
                context.push(param);
                trailing.push(arg);
            }
            Ok(None) => {
                spec.push((*arg.ty).clone());
                misplaced.append(&mut trailing);
            }
            Err(error) => rejected.push(error),
        }
    }

    if context.is_empty() && rejected.is_empty() {
        return None;
    }

    errors.extend(form_errors(method));
    errors.extend(rejected);
    errors.extend(misplaced.into_iter().map(before_spec_param));

    Some(ContextMethod { spec, context })
}

/// The parameters of `sig` but the receiver.
fn typed_params(sig: &Signature) -> impl Iterator<Item = &PatType> {
    sig.inputs.iter().filter_map(|arg| match arg {
        FnArg::Typed(arg) => Some(arg),
        FnArg::Receiver(_) => None,
    })
}

/// The protocol's answer for the parameter `arg`, with its tokens parsed.
fn context_param<Ext>(
    ext: &mut Ext,
    arg: &PatType,
    paths: &Paths,
) -> syn::Result<Option<ResolvedParam>>
where
    Ext: ParseSpecImpl,
{
    ext.context_param(arg, paths)?
        .map(ResolvedParam::parse)
        .transpose()
}

impl ResolvedParam {
    /// Parses the tokens of `param`.
    fn parse(mut param: ContextParam) -> syn::Result<Self> {
        Ok(Self {
            names: bound_names(&mut param.arg.pat),
            arg: param.arg,
            from_call: syn::parse2(param.from_call)?,
            from_ambient: syn::parse2(param.from_ambient)?,
            assertion: syn::parse2(param.assertion)?,
        })
    }
}

/// What keeps a method with context parameters from being split: its trait method resolves them
/// with `.await` before it calls the body on `self`, every generated call names every parameter, and
/// every piece repeats the method's conditions.
fn form_errors(method: &ImplItemFn) -> Vec<syn::Error> {
    let sig = &method.sig;
    let not_async = sig.asyncness.is_none().then(|| {
        syn::Error::new_spanned(
            sig.fn_token,
            "a method with context parameters must be an `async fn`",
        )
    });
    let no_receiver = sig.receiver().is_none().then(|| {
        syn::Error::new_spanned(
            &sig.ident,
            "a method with context parameters must take `&self`",
        )
    });
    let cfg_attr = reject_cfg_attr(&method.attrs, "a method with context parameters").err();
    let conditional = sig.inputs.iter().filter_map(|arg| {
        let attrs = match arg {
            FnArg::Receiver(receiver) => &receiver.attrs,
            FnArg::Typed(arg) => &arg.attrs,
        };

        reject_conditional(attrs).err()
    });

    not_async
        .into_iter()
        .chain(no_receiver)
        .chain(cfg_attr)
        .chain(conditional)
        .collect()
}

/// The error for the context parameter `arg`, which a parameter of the spec follows.
fn before_spec_param(arg: &PatType) -> syn::Error {
    syn::Error::new_spanned(
        arg,
        "a context parameter must come after every parameter of the spec",
    )
}

/// The names that the pattern of a parameter binds, or the pattern itself if it binds none. The
/// pattern is not changed.
fn bound_names(pat: &mut Pat) -> Vec<String> {
    let mut names = BoundNames::default();

    names.visit_pat_mut(pat);

    if names.0.is_empty() {
        return vec![pat.to_token_stream().to_string()];
    }

    names.0
}

/// Collects the names a pattern binds. It visits mutably because that is the `syn` visitor this
/// crate enables, and changes nothing.
#[derive(Default)]
struct BoundNames(Vec<String>);

impl VisitMut for BoundNames {
    fn visit_pat_ident_mut(&mut self, pat: &mut PatIdent) {
        self.0.push(pat.ident.unraw().to_string());
        visit_mut::visit_pat_ident_mut(self, pat);
    }
}
