//! The supertraits of a spec: those every spec has, and those named by `extends(..)`.

use quote::{ToTokens as _, format_ident, quote};
use syn::{ItemTrait, LitStr, Path, TypeParamBound, parse_quote};

use crate::paths::Paths;

use super::bridge::SPEC_CONST;

#[cfg(test)]
mod tests;

/// Adds the bounds every spec needs, so a call can hold the implementation across an `.await`
/// on any thread.
pub(super) fn add_required(item: &mut ItemTrait) {
    let required: [TypeParamBound; 4] = [
        parse_quote!(::core::marker::Sized),
        parse_quote!(::core::marker::Send),
        parse_quote!(::core::marker::Sync),
        parse_quote!('static),
    ];

    item.colon_token.get_or_insert_default();
    item.supertraits.extend(required);
}

/// Checks that every path of `extends(..)` is written the same way in the supertrait list.
pub(super) fn check_extends(extends: &[Path], item: &ItemTrait) -> syn::Result<()> {
    let supertraits: Vec<String> = item
        .supertraits
        .iter()
        .filter_map(|bound| match bound {
            TypeParamBound::Trait(bound) => Some(bound.path.to_token_stream().to_string()),
            _ => None,
        })
        .collect();
    let missing = extends
        .iter()
        .find(|path| !supertraits.contains(&path.to_token_stream().to_string()));

    let Some(path) = missing else {
        return Ok(());
    };

    Err(syn::Error::new_spanned(
        path,
        format!(
            "`{}` is not a supertrait of `{}`; `extends` lists supertraits as the trait writes them",
            path_text(path),
            item.ident
        ),
    ))
}

/// The value of the hidden descriptor constant: the spec's id and the descriptors of the specs
/// it extends.
pub(super) fn descriptor(id: &LitStr, extends: &[Path], paths: &Paths) -> syn::Expr {
    let descriptor = paths.core("spec::SpecDescriptor");
    let spec_const = format_ident!("{SPEC_CONST}");
    let extends = extends
        .iter()
        .map(|path| quote!(<Self as #path>::#spec_const));

    parse_quote! {
        &#descriptor::new(#id).extends(&[#(#extends),*])
    }
}

/// `path` as it is written in source, without the spaces of a token stream.
fn path_text(path: &Path) -> String {
    path.to_token_stream().to_string().replace(' ', "")
}
