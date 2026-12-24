//! The accessors of a spec's client: one per spec named by `extends(..)`, which gives that spec's
//! client over the same transport.

use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt as _;
use syn::{Ident, Path, PathArguments};

use crate::client::client_ident;
use crate::paths::Paths;

use super::names::snake_case_ident;

#[cfg(test)]
mod tests;

/// The function every client has of its own, whose name neither an operation nor an accessor can
/// take. The others are those of the `SpecClient` trait, which a client's own method hides.
const CONSTRUCTOR: &str = "new";

/// The method of a client that gives the client of an extended spec.
struct Accessor {
    /// The method's name: the last segment of the spec's path in snake case.
    ident: Ident,
    /// The name of the extended spec, the last segment of its path.
    spec: Ident,
    /// The path of the extended spec's client type, beside the spec.
    client: Path,
}

/// The methods a spec's client has apart from those of its operations: its constructor and an
/// accessor per extended spec.
pub(super) struct ClientSurface {
    accessors: Vec<Accessor>,
}

impl ClientSurface {
    /// The methods of the client of a spec that extends the specs `extends`.
    ///
    /// # Errors
    ///
    /// When a path gives no name for its accessor, or the name of the constructor or of
    /// another accessor.
    pub(super) fn new(extends: &[Path]) -> syn::Result<Self> {
        let mut surface = Self {
            accessors: Vec::with_capacity(extends.len()),
        };

        for path in extends {
            let accessor = Accessor::new(path)?;

            if let Some(owner) = surface.owner_of(&accessor.ident) {
                return Err(syn::Error::new(
                    accessor.spec.span(),
                    format!(
                        "the client of a spec already has a method `{}`{owner}; import `{}` and \
                         its client under other names",
                        accessor.ident.unraw(),
                        accessor.spec
                    ),
                ));
            }

            surface.accessors.push(accessor);
        }

        Ok(surface)
    }

    /// Checks that the client method `method` of the operation `op` has a name of its own.
    pub(super) fn check_operation(&self, op: &Ident, method: &Ident) -> syn::Result<()> {
        let Some(owner) = self.owner_of(method) else {
            return Ok(());
        };

        Err(syn::Error::new(
            op.span(),
            format!(
                "the client of a spec has its own method `{}`{owner}; rename the operation",
                method.unraw()
            ),
        ))
    }

    /// The `impl` blocks with the accessors of the client `client_ident`, or `None` without any.
    /// `paths` gives the `SpecClient` trait they build a client through.
    ///
    /// One block is for a client that owns its transport and lends it, the other for a client
    /// that borrows it and hands that borrow on, so that what it returns can outlive it.
    pub(super) fn accessor_impls(
        &self,
        client_ident: &Ident,
        paths: &Paths,
    ) -> Option<TokenStream> {
        let spec_client = paths.core("spec::SpecClient");
        let owned = self
            .accessors
            .iter()
            .map(|accessor| accessor.method(&spec_client, &quote!(&C), &quote!(&self.0)));
        let borrowed = self
            .accessors
            .iter()
            .map(|accessor| accessor.method(&spec_client, &quote!(&'t C), &quote!(self.0)));

        (!self.accessors.is_empty()).then(|| {
            quote! {
                #[allow(dead_code)]
                impl<C> #client_ident<C> {
                    #(#owned)*
                }

                #[allow(dead_code)]
                impl<'t, C> #client_ident<C, &'t C> {
                    #(#borrowed)*
                }
            }
        })
    }

    /// Whether the client already has a method `method`: what an error adds about it, which names
    /// the extended spec of an accessor.
    fn owner_of(&self, method: &Ident) -> Option<String> {
        let name = method.unraw();
        let accessor = self
            .accessors
            .iter()
            .find(|accessor| accessor.ident.unraw() == name);

        if name == CONSTRUCTOR {
            return Some(String::new());
        }

        accessor.map(|accessor| format!(" for the extended spec `{}`", accessor.spec))
    }
}

impl Accessor {
    /// The accessor of the client of the spec at `path`.
    fn new(path: &Path) -> syn::Result<Self> {
        let mut client = path.clone();
        let last = client
            .segments
            .last_mut()
            .expect("a parsed path has a segment");
        let ident = snake_case_ident(&last.ident).ok_or_else(|| {
            syn::Error::new(
                last.ident.span(),
                format!(
                    "`{}` gives no name for the accessor of its client; import it and its client \
                     under other names",
                    last.ident
                ),
            )
        })?;
        let client_name = client_ident(&last.ident);
        let spec = std::mem::replace(&mut last.ident, client_name);

        last.arguments = PathArguments::None;

        Ok(Self {
            ident,
            spec,
            client,
        })
    }

    /// The method, whose client holds the transport as the type `holder`, given by the expression
    /// `transport`, and is built through the trait `spec_client`.
    fn method(
        &self,
        spec_client: &Path,
        holder: &TokenStream,
        transport: &TokenStream,
    ) -> TokenStream {
        let Self {
            ident,
            spec,
            client,
        } = self;
        let doc = format!(
            " The client of the extended spec `{}`, over the same transport.",
            spec.unraw()
        );

        quote! {
            #[doc = #doc]
            pub fn #ident(&self) -> #client<C, #holder> {
                <#client<C, #holder> as #spec_client<C>>::over(#transport)
            }
        }
    }
}
