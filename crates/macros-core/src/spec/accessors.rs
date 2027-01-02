//! The accessors of a spec's client: one per spec named by `extends(..)`, which gives that spec's
//! client over the same transport.

use std::mem;

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens as _, quote};
use syn::ext::IdentExt as _;
use syn::{GenericArgument, Generics, Ident, Lifetime, Path, PathArguments, parse_quote};

use crate::client::{client_ident, instance_param, transport_param, with_instance, with_transport};
use crate::paths::Paths;

use super::generics::{names_self, parameter_names};
use super::names::snake_case_ident;

#[cfg(test)]
mod tests;

/// The function every client has of its own, whose name neither an operation nor an accessor can
/// take. The others are those of the `SpecClient` trait, which a client's own method hides.
const CONSTRUCTOR: &str = "new";

/// The lifetime of the borrowed transport in the accessors of a client that borrows it. The
/// arguments of an extended spec are written beside it, so it has a name no user lifetime has.
const TRANSPORT_LIFETIME: &str = "'__upwell_transport";

/// The diagnostic for `Self` in an argument of an extended spec.
const SELF_ARGUMENT: &str = "the client of an extended spec is named outside the trait and cannot \
                             use `Self`; use a type parameter of the trait instead";

/// The method of a client that gives the client of an extended spec.
struct Accessor {
    /// The method's name: the last segment of the spec's path in snake case.
    ident: Ident,
    /// The name of the extended spec, the last segment of its path.
    spec: Ident,
    /// The path of the extended spec's client type, beside the spec.
    client: Path,
    /// The arguments of the extended spec, which come first among those of its client.
    arguments: Vec<GenericArgument>,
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
    /// another accessor, or has an argument that names `Self`.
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
    /// `generics` are the parameters of the extending spec, and `paths` gives the `SpecClient` trait
    /// they build a client through.
    ///
    /// An accessor calls the extended spec at that spec's own address, whatever implementation its
    /// client calls.
    ///
    /// One block is for a client that owns its transport and lends it, the other for a client
    /// that borrows it and hands that borrow on, so that what it returns can outlive it.
    pub(super) fn accessor_impls(
        &self,
        client_ident: &Ident,
        generics: &Generics,
        paths: &Paths,
    ) -> Option<TokenStream> {
        let spec_client = paths.core("spec::SpecClient");
        let transport = transport_param();
        let instance = instance_param();
        let lifetime = Lifetime::new(TRANSPORT_LIFETIME, Span::call_site());
        let generics = with_instance(generics, parse_quote!(#instance));
        let owning = with_transport(&generics);
        let mut borrowing = owning.clone();
        let owned = self
            .accessors
            .iter()
            .map(|accessor| accessor.method(&spec_client, &quote!(&#transport), &quote!(&self.0)));
        let borrowed = self.accessors.iter().map(|accessor| {
            accessor.method(
                &spec_client,
                &quote!(&#lifetime #transport),
                &quote!(self.0),
            )
        });

        borrowing.params.insert(0, parse_quote!(#lifetime));

        let arguments = parameter_names(&generics);
        let (owning_impl, owning_args, where_clause) = owning.split_for_impl();
        let (borrowing_impl, _, _) = borrowing.split_for_impl();

        (!self.accessors.is_empty()).then(|| {
            quote! {
                #[allow(dead_code)]
                impl #owning_impl #client_ident #owning_args #where_clause {
                    #(#owned)*
                }

                #[allow(dead_code)]
                impl #borrowing_impl #client_ident<
                    #(#arguments,)* #transport, &#lifetime #transport
                > #where_clause {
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
        let spec = &path
            .segments
            .last()
            .expect("a parsed path has a segment")
            .ident;
        let ident = snake_case_ident(spec).ok_or_else(|| {
            syn::Error::new(
                spec.span(),
                format!(
                    "`{spec}` gives no name for the accessor of its client; import it and its \
                     client under other names"
                ),
            )
        })?;
        let (client, arguments) = client_path(path, client_ident, SELF_ARGUMENT)?;

        Ok(Self {
            ident,
            spec: spec.clone(),
            client,
            arguments,
        })
    }

    /// The method, whose client holds the transport as the type `holder`, given by the expression
    /// `held`, and is built through the trait `spec_client`.
    fn method(&self, spec_client: &Path, holder: &TokenStream, held: &TokenStream) -> TokenStream {
        let Self {
            ident,
            spec,
            client,
            arguments,
        } = self;
        let transport = transport_param();
        let client = quote!(#client<#(#arguments,)* #transport, #holder>);
        let doc = format!(
            " The client of the extended spec `{}`, over the same transport.",
            spec.unraw()
        );

        quote! {
            #[doc = #doc]
            pub fn #ident(&self) -> #client {
                <#client as #spec_client<#transport>>::over(#held)
            }
        }
    }
}

/// The path of a client type of the spec at `spec`, which `name` names from the last segment of the
/// path, and the arguments of the spec, which come first among those of the client.
///
/// # Errors
///
/// With the diagnostic `self_argument`, when an argument of the spec names `Self`.
pub(crate) fn client_path(
    spec: &Path,
    name: impl FnOnce(&Ident) -> Ident,
    self_argument: &str,
) -> syn::Result<(Path, Vec<GenericArgument>)> {
    let mut client = spec.clone();
    let last = client
        .segments
        .last_mut()
        .expect("a parsed path has a segment");
    let arguments = client_arguments(mem::replace(&mut last.arguments, PathArguments::None));

    last.ident = name(&last.ident);

    match arguments
        .iter()
        .find(|argument| names_self(argument.to_token_stream()))
    {
        Some(argument) => Err(syn::Error::new_spanned(argument, self_argument)),
        None => Ok((client, arguments)),
    }
}

/// The arguments of the path of a spec, as `extends(..)` or an `impl` header writes it, that the
/// spec's client has too: all but the constraints on
/// associated types, such as `Item = u8`.
fn client_arguments(arguments: PathArguments) -> Vec<GenericArgument> {
    let PathArguments::AngleBracketed(arguments) = arguments else {
        return Vec::new();
    };

    arguments
        .args
        .into_iter()
        .filter(|argument| {
            matches!(
                argument,
                GenericArgument::Type(_) | GenericArgument::Const(_) | GenericArgument::Lifetime(_)
            )
        })
        .collect()
}
