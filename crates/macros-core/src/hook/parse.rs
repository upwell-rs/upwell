//! Parsing of `#[hook(..)]` attributes and of the methods that carry them.

use syn::punctuated::Punctuated;
use syn::{FnArg, Ident, ImplItemFn, LitStr, Meta, Path, Token, Type};

use crate::attr;

/// One hook parameter: its (kind-input) type and optional `#[config("path")]`.
pub(super) struct HookParamInfo {
    pub(super) ty: Type,
    pub(super) path: Option<LitStr>,
}

/// The parsed `#[hook(Kind[, observe][, always])]` attribute.
pub struct HookAttr {
    pub(super) kind: Path,
    pub(super) observe: bool,
    pub(super) always: bool,
}

/// The parsed shape of a `#[hook(Kind)]` method.
pub struct HookInfo {
    pub(super) ident: syn::Ident,
    pub(super) attr: HookAttr,
    pub(super) takes_self: bool,
    pub(super) params: Vec<HookParamInfo>,
    pub(super) is_result: bool,
}

/// Parses a `#[hook(kind)]` method, stripping per-parameter `#[config("..")]` attributes so
/// the re-emitted method stays valid. `attr` is the parsed `#[hook(..)]` attribute, already
/// removed by the caller.
pub fn parse_hook(method: &mut ImplItemFn, attr: HookAttr) -> syn::Result<HookInfo> {
    if method.sig.asyncness.is_none() {
        return Err(syn::Error::new_spanned(
            &method.sig,
            "#[hook] methods must be async",
        ));
    }

    let mut takes_self = false;
    let mut params = Vec::new();

    for arg in &mut method.sig.inputs {
        match arg {
            FnArg::Receiver(receiver) => {
                if receiver.reference.is_none() || receiver.mutability.is_some() {
                    return Err(syn::Error::new_spanned(
                        receiver,
                        "a #[hook] receiver must be `&self` (or omit `self` entirely)",
                    ));
                }

                takes_self = true;
            }

            FnArg::Typed(typed) => {
                let path = take_config_path(&mut typed.attrs)?;

                params.push(HookParamInfo {
                    ty: (*typed.ty).clone(),
                    path,
                });
            }
        }
    }

    Ok(HookInfo {
        ident: method.sig.ident.clone(),
        attr,
        takes_self,
        params,
        is_result: attr::result_type_args(&method.sig.output).is_some(),
    })
}

/// Removes a `#[config("path")]` attribute from a parameter, returning its path literal.
fn take_config_path(attrs: &mut Vec<syn::Attribute>) -> syn::Result<Option<LitStr>> {
    let Some(pos) = attrs.iter().position(|a| a.path().is_ident("config")) else {
        return Ok(None);
    };

    let attr = attrs.remove(pos);

    let Meta::List(list) = &attr.meta else {
        return Err(syn::Error::new_spanned(
            &attr,
            "expected #[config(\"path\")]",
        ));
    };

    let path = syn::parse2::<LitStr>(list.tokens.clone())?;

    Ok(Some(path))
}

/// The flags a `#[hook(Kind, ..)]` attribute accepts after its kind.
const HOOK_FLAGS: [&str; 2] = ["observe", "always"];

/// Parses a `#[hook(Kind[, observe][, always])]` attribute: the kind path, then optional
/// flags declaring an observer role and untargeted routing, each at most once.
pub fn parse_hook_attr(attr: &syn::Attribute) -> syn::Result<HookAttr> {
    let Meta::List(list) = &attr.meta else {
        return Err(syn::Error::new_spanned(
            attr,
            "expected #[hook(Kind)] naming a hook kind type",
        ));
    };

    let (kind, flags) = list.parse_args_with(|input: syn::parse::ParseStream| {
        let kind = input.parse::<Path>()?;
        let mut flags = Punctuated::<Ident, Token![,]>::new();

        if input.parse::<Option<Token![,]>>()?.is_some() {
            flags = Punctuated::parse_terminated(input)?;
        }

        Ok((kind, flags))
    })?;

    if let Some(flag) = HOOK_FLAGS.iter().find(|flag| kind.is_ident(flag)) {
        return Err(syn::Error::new_spanned(
            &kind,
            format!("expected a hook kind before `{flag}`, as in #[hook(Kind, {flag})]"),
        ));
    }

    let mut parsed = HookAttr {
        kind,
        observe: false,
        always: false,
    };

    for flag in flags {
        let slot = match flag.to_string().as_str() {
            "observe" => &mut parsed.observe,
            "always" => &mut parsed.always,
            _ => {
                return Err(syn::Error::new_spanned(
                    flag,
                    "unknown hook flag: expected `observe` or `always`",
                ));
            }
        };

        if *slot {
            return Err(syn::Error::new_spanned(flag, "duplicate hook flag"));
        }

        *slot = true;
    }

    Ok(parsed)
}
