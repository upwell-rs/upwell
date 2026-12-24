//! How visibilities and paths written beside a spec trait read inside its module.

use syn::{Ident, Path, Visibility, parse_quote};

#[cfg(test)]
mod tests;

/// `path`, written in a module, as a module inside that one names it: `self` becomes `super`
/// and `super` gains another `super`. Every other path is returned as written.
fn from_inner_module(path: &Path) -> Path {
    let mut inner = path.clone();

    if path.leading_colon.is_some() {
        return inner;
    }

    match inner.segments.first_mut() {
        Some(first) if first.ident == "self" => {
            first.ident = Ident::new("super", first.ident.span());
        }
        Some(first) if first.ident == "super" => inner.segments.insert(0, parse_quote!(super)),
        _ => {}
    }

    inner
}

/// The visibility inside a module of an item that is to be as visible as one with `vis` beside
/// that module.
pub(super) fn inner_visibility(vis: &Visibility) -> Visibility {
    let restricted = match vis {
        Visibility::Public(_) => return vis.clone(),
        Visibility::Inherited => return parse_quote!(pub(super)),
        Visibility::Restricted(restricted) => restricted,
    };
    let path = from_inner_module(&restricted.path);

    match restricted.path.segments.first() {
        Some(first) if first.ident != "self" && first.ident != "super" => vis.clone(),
        _ if path.is_ident("super") => parse_quote!(pub(super)),
        _ => parse_quote!(pub(in #path)),
    }
}
