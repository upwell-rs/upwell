//! The names of a spec's module: its own, its markers' and those it reserves.

use std::collections::HashMap;

use heck::{ToSnakeCase as _, ToUpperCamelCase as _};
use syn::Ident;
use syn::ext::IdentExt as _;
use syn::parse::Parser as _;

use super::operation::ClaimedOp;

#[cfg(test)]
mod tests;

/// The name of the descriptor constant of a spec's module.
pub(super) const DESCRIPTOR_CONST: &str = "SPEC";

/// The type in a spec's module that stands for the spec where its descriptor's value is written,
/// beside the trait.
pub(super) const DESCRIPTOR_HOLDER: &str = "__UpwellSpec";

/// The trait in a spec's module through which the module names the descriptor's type and value.
pub(super) const DESCRIPTOR_TRAIT: &str = "__UpwellDescribed";

/// The name of the marker type of the operation `op`: its name in PascalCase, with the span of
/// `op`. A protocol names the marker in its tokens by its path,
/// [`SpecContext::marker_path`](super::SpecContext::marker_path).
///
/// # Errors
///
/// When the PascalCase form of the name is no identifier, as for `__` or `self_`.
pub fn marker_ident(op: &Ident) -> syn::Result<Ident> {
    let name = op.unraw().to_string().to_upper_camel_case();

    syn::parse_str::<Ident>(&name)
        .map(|marker| Ident::new(&marker.to_string(), op.span()))
        .map_err(|_| {
            syn::Error::new(
                op.span(),
                format!("`{op}` cannot name an operation: `{name}` is not a marker type name"),
            )
        })
}

/// The name of the module of the spec trait `trait_ident`: the `ops` argument, or the trait's
/// name in snake case, raw if that is a keyword.
///
/// # Errors
///
/// When the trait's name in snake case is no identifier or a keyword that cannot be a raw one,
/// and when the module would have the trait's own name.
pub(super) fn module_ident(ops: Option<Ident>, trait_ident: &Ident) -> syn::Result<Ident> {
    let module = match ops {
        Some(ops) => ops,
        None => snake_case_ident(trait_ident).ok_or_else(|| no_module_name(trait_ident))?,
    };
    let trait_name = trait_ident.unraw();

    if module.unraw() != trait_name {
        return Ok(module);
    }

    Err(syn::Error::new(
        module.span(),
        format!(
            "the module of the spec would have the trait's name `{trait_name}`; name it with \
             `ops = ..`"
        ),
    ))
}

/// The name of the trait `trait_ident` in snake case, which need not be an identifier.
fn snake_case_name(trait_ident: &Ident) -> String {
    trait_ident.unraw().to_string().to_snake_case()
}

/// The name of the trait `trait_ident` in snake case as an identifier, raw if that is a keyword,
/// or `None` if it is no identifier or a keyword that cannot be a raw one.
pub(super) fn snake_case_ident(trait_ident: &Ident) -> Option<Ident> {
    let name = snake_case_name(trait_ident);
    let span = trait_ident.span();
    let is_word = !matches!(name.as_str(), "crate" | "self" | "super")
        && Ident::parse_any.parse_str(&name).is_ok();
    let is_plain = name != "gen" && syn::parse_str::<Ident>(&name).is_ok();

    is_word.then(|| {
        if is_plain {
            Ident::new(&name, span)
        } else {
            Ident::new_raw(&name, span)
        }
    })
}

/// The error for a trait whose name in snake case cannot name the module of the spec.
fn no_module_name(trait_ident: &Ident) -> syn::Error {
    let name = snake_case_name(trait_ident);
    let shown = if name.is_empty() {
        trait_ident.to_string()
    } else {
        name
    };

    syn::Error::new(
        trait_ident.span(),
        format!("`{shown}` cannot name a module; name it with `ops = ..`"),
    )
}

/// The marker name of every operation, in order.
///
/// Two operations may share a marker name when both are conditional, since at most one of them
/// may be compiled; the compiler reports them if both are.
pub(super) fn markers(ops: &[ClaimedOp]) -> syn::Result<Vec<Ident>> {
    let mut seen: HashMap<String, &ClaimedOp> = HashMap::new();
    let mut markers = Vec::with_capacity(ops.len());

    for op in ops {
        let marker = unreserved_marker(&op.sig.ident)?;

        if let Some(first) = seen.insert(marker.to_string(), op)
            && (first.cfgs.is_empty() || op.cfgs.is_empty())
        {
            return Err(syn::Error::new(
                op.sig.ident.span(),
                format!(
                    "the operations `{}` and `{}` would both have the marker `{marker}`",
                    first.sig.ident, op.sig.ident
                ),
            ));
        }

        markers.push(marker);
    }

    Ok(markers)
}

/// The marker name of the operation `op`, which is not one of the module's own names.
fn unreserved_marker(op: &Ident) -> syn::Result<Ident> {
    let marker = marker_ident(op)?;

    if [DESCRIPTOR_CONST, DESCRIPTOR_HOLDER, DESCRIPTOR_TRAIT]
        .iter()
        .all(|reserved| marker != reserved)
    {
        return Ok(marker);
    }

    Err(syn::Error::new(
        op.span(),
        format!("`{op}` cannot name an operation: `{marker}` is the spec's descriptor"),
    ))
}
