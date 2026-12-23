//! The base arguments of a spec macro.

use syn::ext::IdentExt as _;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, LitStr, Token};

use crate::attr::parse_path_override;
use crate::extend::{NoExt, ParseKeyed, eat_comma, unknown_key_error};
use crate::paths::Paths;

#[cfg(test)]
mod tests;

/// The common spec-macro keys, for the "unknown argument" diagnostic.
const SPEC_KEYS: &[&str] = &[
    "id",
    "version",
    "name",
    "ops",
    "default_codec",
    "extends",
    "upwell",
    "crate",
];

/// The base arguments of a spec macro: the common keys plus the extension `Ext`, which
/// contributes its own. All common keys are optional. Any other key is delegated to the
/// extension's [`parse_keyed`](ParseKeyed::parse_keyed).
#[derive(Default)]
pub struct SpecArgs<Ext = NoExt> {
    /// The spec's identifier (`id = ".."`).
    pub id: Option<LitStr>,
    /// The spec's version (`version = ".."`).
    pub version: Option<LitStr>,
    /// The spec's name (`name = ".."`).
    pub name: Option<LitStr>,
    /// The name of the generated operation-marker module (`ops = ident`).
    pub ops: Option<Ident>,
    /// The codec the spec uses by default (`default_codec = path`).
    pub default_codec: Option<syn::Path>,
    /// The supertraits that are specs themselves (`extends(A, B)`).
    pub extends: Vec<syn::Path>,
    /// Override for the core `upwell` facade root (`upwell = ::path`).
    pub upwell: Option<syn::Path>,
    /// Override for the plugin own-types root (`crate = ::path`).
    pub krate: Option<syn::Path>,
    /// The macro extension.
    pub ext: Ext,
}

impl<Ext: ParseKeyed> SpecArgs<Ext> {
    /// Resolves the crate [`Paths`] for this invocation: the macro's `default` roots with any
    /// `upwell =` / `crate =` overrides applied.
    pub fn paths(&self, default: Paths) -> Paths {
        default.resolve(self.upwell.clone(), self.krate.clone())
    }
}

impl<Ext: ParseKeyed> Parse for SpecArgs<Ext> {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut args = SpecArgs::<Ext>::default();

        while !input.is_empty() {
            let key = Ident::parse_any(input)?;

            match key.to_string().as_str() {
                "id" => args.id = Some(parse_value(input)?),
                "version" => args.version = Some(parse_value(input)?),
                "name" => args.name = Some(parse_value(input)?),
                "ops" => args.ops = Some(parse_value(input)?),
                "default_codec" => args.default_codec = Some(parse_value(input)?),
                "extends" => args.extends.extend(parse_extends(input)?),
                "upwell" => args.upwell = Some(parse_path_override(input)?),
                "crate" => args.krate = Some(parse_path_override(input)?),

                _ => {
                    if !args.ext.parse_keyed(&key, input)? {
                        return Err(unknown_key_error::<Ext>(&key, SPEC_KEYS));
                    }
                }
            }

            eat_comma(input);
        }

        Ok(args)
    }
}

/// Parses the `= value` half of an argument.
fn parse_value<T: Parse>(input: ParseStream) -> syn::Result<T> {
    input.parse::<Token![=]>()?;

    input.parse()
}

/// Parses the `(A, B)` half of `extends(A, B)`.
fn parse_extends(input: ParseStream) -> syn::Result<Punctuated<syn::Path, Token![,]>> {
    let content;
    syn::parenthesized!(content in input);

    Punctuated::parse_terminated(&content)
}
