//! The supertraits of a spec: those every spec has, and those named by `extends(..)`.

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens as _;
use syn::{ItemTrait, Path, PathArguments, TypeParamBound, parse_quote};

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

/// `path` as it is written in source: without the spaces of a token stream, but for one between two
/// words, such as in `dyn Ev`.
pub(crate) fn path_text(path: &Path) -> String {
    let mut text = String::new();

    push_tokens(path.to_token_stream(), &mut text, false);

    text
}

/// Appends `tokens` to `text`, which ends in a word if `after_word`, and returns whether it does
/// then. A word is an identifier, a keyword or a literal, and a lifetime ends in one.
fn push_tokens(tokens: TokenStream, text: &mut String, mut after_word: bool) -> bool {
    for tree in tokens {
        after_word = match tree {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };

                text.push_str(open);

                let inner = push_tokens(group.stream(), text, after_word && open.is_empty());

                text.push_str(close);

                inner && close.is_empty()
            }
            TokenTree::Punct(punct) => {
                if after_word && punct.as_char() == '\'' {
                    text.push(' ');
                }

                text.push(punct.as_char());

                false
            }
            word => {
                if after_word {
                    text.push(' ');
                }

                text.push_str(&word.to_string());

                true
            }
        };
    }

    after_word
}

/// `path` as a value or a `use` declaration can name it, without the generic arguments of its last
/// segment.
pub(crate) fn without_arguments(path: &Path) -> Path {
    let mut path = path.clone();

    if let Some(last) = path.segments.last_mut() {
        last.arguments = PathArguments::None;
    }

    path
}
