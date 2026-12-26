//! The arguments of an impl-block macro.

use syn::parse::{Parse, ParseStream};
use syn::{Ident, Token, Visibility};

use crate::extend::{NoExt, ParseKeyed, eat_comma, eat_eq, unknown_key_error};
use crate::paths::Paths;

#[cfg(test)]
mod tests;

/// The diagnostic for a value of `client` that is not a visibility and a name.
const CLIENT_FORM: &str = "expected an optional visibility and the name of the client, such as \
                           `client = pub UserClient`";

/// The value of `client = <vis> Name`, which names the client of an implementation of a spec.
pub(super) struct ClientName {
    /// The visibility of the client.
    pub(super) vis: Visibility,
    /// The name of the client.
    pub(super) ident: Ident,
}

/// The base arguments of an impl-block macro: the common keys plus the extension `Ext`, which
/// contributes its own keyed args, per-method parsing, and emission.
///
/// `factory_slice = Name` names where an inherent block registers its factories and hooks.
/// `client = <vis> Name` on an implementation of a spec generates the client of that implementation
/// as the type `Name`, for every protocol alike; see [`ParseSpecImpl`](super::ParseSpecImpl).
///
/// `MethodArgs<NoExt>` is `#[methods]`; `MethodArgs<Rpcs>` is `#[handlers]`.
#[derive(Default)]
pub struct MethodArgs<Ext = NoExt> {
    pub(super) factory_slice: Option<Ident>,
    pub(super) client: Option<ClientName>,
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
                "client" => {
                    if args.client.replace(parse_client(&key, input)?).is_some() {
                        return Err(syn::Error::new(key.span(), "duplicate `client` argument"));
                    }
                }
                "upwell" => args.upwell = Some(crate::attr::parse_path_override(input)?),
                "crate" => args.krate = Some(crate::attr::parse_path_override(input)?),

                _ => {
                    if !args.ext.parse_keyed(&key, input)? {
                        return Err(unknown_key_error::<Ext>(
                            &key,
                            &["factory_slice", "client", "upwell", "crate"],
                        ));
                    }
                }
            }

            eat_comma(input);
        }

        Ok(args)
    }
}

/// Parses `= <vis> Name` after the key `key`.
fn parse_client(key: &Ident, input: ParseStream) -> syn::Result<ClientName> {
    let missing = || syn::Error::new(key.span(), CLIENT_FORM);

    input.parse::<Token![=]>().map_err(|_| missing())?;

    let vis = input.parse()?;

    if at_end(input) {
        return Err(missing());
    }

    let ident = input
        .parse()
        .map_err(|_| syn::Error::new(input.span(), CLIENT_FORM))?;

    if at_end(input) {
        return Ok(ClientName { vis, ident });
    }

    Err(syn::Error::new(input.span(), CLIENT_FORM))
}

/// Whether no more of the value of an argument follows.
fn at_end(input: ParseStream) -> bool {
    input.is_empty() || input.peek(Token![,])
}
