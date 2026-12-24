//! The arguments of an impl-block macro.

use syn::Ident;
use syn::parse::{Parse, ParseStream};

use crate::extend::{NoExt, ParseKeyed, eat_comma, eat_eq, unknown_key_error};
use crate::paths::Paths;

/// The base arguments of an impl-block macro: the common `factory_slice` key plus the
/// extension `Ext`, which contributes its own keyed args, per-method parsing, and emission.
/// `MethodArgs<NoExt>` is `#[methods]`; `MethodArgs<Rpcs>` is `#[handlers]`.
#[derive(Default)]
pub struct MethodArgs<Ext = NoExt> {
    pub(super) factory_slice: Option<Ident>,
    upwell: Option<syn::Path>,
    krate: Option<syn::Path>,
    pub(super) ext: Ext,
}

impl<Ext: ParseKeyed> MethodArgs<Ext> {
    /// Resolves the crate [`Paths`] for this invocation: the macro's `default` roots with any
    /// `upwell =` / `crate =` overrides applied.
    pub fn paths(&self, default: Paths) -> Paths {
        default.resolve(self.upwell.clone(), self.krate.clone())
    }
}

impl<Ext: ParseKeyed> Parse for MethodArgs<Ext> {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut args = MethodArgs::<Ext>::default();

        while !input.is_empty() {
            let key: Ident = input.parse()?;

            match key.to_string().as_str() {
                "factory_slice" => {
                    eat_eq(input)?;
                    args.factory_slice = Some(input.parse()?);
                }
                "upwell" => args.upwell = Some(crate::attr::parse_path_override(input)?),
                "crate" => args.krate = Some(crate::attr::parse_path_override(input)?),

                _ => {
                    if !args.ext.parse_keyed(&key, input)? {
                        return Err(unknown_key_error::<Ext>(
                            &key,
                            &["factory_slice", "upwell", "crate"],
                        ));
                    }
                }
            }

            eat_comma(input);
        }

        Ok(args)
    }
}
