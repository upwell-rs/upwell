//! The associated types of an operation's `Operation` impl, from the tokens a protocol handed in.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote_spanned};
use syn::spanned::Spanned as _;
use syn::visit_mut::{self, VisitMut};
use syn::{Ident, Lifetime, Type, TypeReference};

#[cfg(test)]
mod tests;

/// The diagnostic for a borrowed request, response or error type.
const BORROWED_TYPE: &str =
    "an operation's input, output and error types cannot borrow: `Operation` types are `'static`";

/// `type <name> = <tokens>;`, with the span of the type, so the compiler's errors about the item,
/// such as a private type in a public impl, point at the type.
///
/// # Errors
///
/// When `tokens` are not a type, or the type borrows.
pub(super) fn associated_type(name: &str, tokens: &TokenStream) -> syn::Result<TokenStream> {
    let mut ty: Type = syn::parse2(tokens.clone())?;
    let mut finder = BorrowFinder::default();
    let span = first_ident_span(tokens.clone()).unwrap_or_else(|| ty.span());
    let name = Ident::new(name, span);

    finder.visit_type_mut(&mut ty);

    if let Some(error) = finder.error {
        return Err(error);
    }

    Ok(quote_spanned!(span=> type #name = #ty;))
}

/// The span of the first identifier in `tokens`, also inside groups. The group of a type a
/// protocol builds, such as a tuple of parameter types, has no span in the user's source, while
/// the names in it do.
fn first_ident_span(tokens: TokenStream) -> Option<Span> {
    tokens.into_iter().find_map(|tree| match tree {
        TokenTree::Ident(ident) => Some(ident.span()),
        TokenTree::Group(group) => first_ident_span(group.stream()),
        _ => None,
    })
}

/// Finds a reference or a lifetime that keeps a type from being `'static`, and keeps the first
/// one. It visits mutably because that is the `syn` visitor this crate enables, and changes
/// nothing.
#[derive(Default)]
struct BorrowFinder {
    error: Option<syn::Error>,
}

impl BorrowFinder {
    /// Records the borrow at `tokens`, unless one was found before.
    fn report(&mut self, tokens: &impl ToTokens) {
        self.error
            .get_or_insert_with(|| syn::Error::new_spanned(tokens, BORROWED_TYPE));
    }
}

impl VisitMut for BorrowFinder {
    fn visit_type_reference_mut(&mut self, ty: &mut TypeReference) {
        if ty.lifetime.is_none() {
            self.report(ty);
        }

        visit_mut::visit_type_reference_mut(self, ty);
    }

    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        if lifetime.ident != "static" {
            self.report(lifetime);
        }
    }
}
