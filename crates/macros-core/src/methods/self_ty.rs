//! The name of the type an impl block is for.

use syn::Type;

#[cfg(test)]
mod tests;

/// Extracts the bare identifier of the impl's self type, erroring on anything but a plain path
/// type (e.g. `Greeter` or `Greeter<T>`). Shared by the impl-block extensions.
pub fn self_ty_ident(ty: &Type) -> syn::Result<syn::Ident> {
    match ungrouped(ty) {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|segment| segment.ident.clone())
            .ok_or_else(|| syn::Error::new_spanned(ty, "expected a named type")),

        _ => Err(syn::Error::new_spanned(
            ty,
            "an impl-block macro must be applied to an impl of a named type",
        )),
    }
}

/// The type inside any parentheses and invisible groups, such as the one around a `$t:ty`
/// macro fragment.
pub(crate) fn ungrouped(ty: &Type) -> &Type {
    match ty {
        Type::Group(group) => ungrouped(&group.elem),
        Type::Paren(paren) => ungrouped(&paren.elem),
        _ => ty,
    }
}
