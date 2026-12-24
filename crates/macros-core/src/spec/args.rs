//! The base arguments of a spec macro.

use std::collections::HashSet;

use quote::ToTokens as _;
use syn::ext::IdentExt as _;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Ident, LitStr, Token};

use crate::attr::parse_value;
use crate::extend::{NoExt, ParseKeyed, unknown_key_error};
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
#[non_exhaustive]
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
    ///
    /// The client of the spec `path::A` is named as `path::AClient`. A spec that is imported under
    /// another name needs its client imported under the matching one.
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
        let mut extends = None;

        while !input.is_empty() {
            let key = Ident::parse_any(input)?;

            match key.to_string().as_str() {
                "id" => set_once(&mut args.id, &key, parse_value(input)?)?,
                "version" => set_once(&mut args.version, &key, parse_value(input)?)?,
                "name" => set_once(&mut args.name, &key, parse_value(input)?)?,
                "ops" => set_once(&mut args.ops, &key, parse_value(input)?)?,
                "default_codec" => set_once(&mut args.default_codec, &key, parse_value(input)?)?,
                "extends" => set_once(&mut extends, &key, parse_extends(input)?)?,
                "upwell" => set_once(&mut args.upwell, &key, parse_value(input)?)?,
                "crate" => set_once(&mut args.krate, &key, parse_value(input)?)?,

                _ => {
                    if !args.ext.parse_keyed(&key, input)? {
                        return Err(unknown_key_error::<Ext>(&key, SPEC_KEYS));
                    }
                }
            }

            if input.is_empty() {
                break;
            }

            input.parse::<Token![,]>()?;
        }

        args.extends = extends.unwrap_or_default();

        Ok(args)
    }
}

/// Stores the value of `key`, rejecting a key that was already given.
fn set_once<T>(slot: &mut Option<T>, key: &Ident, value: T) -> syn::Result<()> {
    if slot.replace(value).is_some() {
        return Err(syn::Error::new(
            key.span(),
            format!("duplicate `{key}` argument"),
        ));
    }

    Ok(())
}

/// Parses the `(A, B)` half of `extends(A, B)`, rejecting a path listed twice.
fn parse_extends(input: ParseStream) -> syn::Result<Vec<syn::Path>> {
    let content;
    syn::parenthesized!(content in input);

    let paths = Punctuated::<syn::Path, Token![,]>::parse_terminated(&content)?;
    let mut seen = HashSet::new();
    let repeated = paths
        .iter()
        .find(|path| !seen.insert(path.to_token_stream().to_string()));

    if let Some(path) = repeated {
        return Err(syn::Error::new_spanned(path, "duplicate path in `extends`"));
    }

    Ok(paths.into_iter().collect())
}
