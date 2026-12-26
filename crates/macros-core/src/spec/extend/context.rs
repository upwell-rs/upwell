//! What a protocol is told about the spec trait.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Generics, Ident, Path, Type, parse_quote};

use crate::client::instance_param;
use crate::paths::Paths;
use crate::spec::marker_ident;

use super::SpecProtocol;

/// What the framework knows about the spec trait while its methods are parsed. Build it with
/// [`SpecContext::new`].
#[non_exhaustive]
pub struct SpecContext {
    /// The spec trait's name.
    pub trait_ident: Ident,
    /// The resolved crate roots.
    pub paths: Paths,
    /// The protocol-wide facts, from
    /// [`ParseSpecMethod::spec_context`](super::ParseSpecMethod::spec_context).
    pub protocol: SpecProtocol,
    /// The name of the module beside the trait that holds the operations' markers, from the `ops`
    /// argument or the trait's name.
    pub module: Ident,
    /// The trait's `#[doc]` attributes.
    pub docs: Vec<syn::Attribute>,
    /// See [`generics`](Self::generics).
    generics: Generics,
}

impl SpecContext {
    /// Describes the spec trait `trait_ident` of the protocol `protocol`, whose markers are in
    /// the module `module`. The spec expansion calls this, and so does a protocol crate that
    /// tests its
    /// [`ParseSpecMethod::parse_spec_method`](super::ParseSpecMethod::parse_spec_method).
    ///
    /// There are no `#[doc]` attributes and no generic parameters.
    #[must_use]
    pub fn new(trait_ident: Ident, paths: Paths, protocol: SpecProtocol, module: Ident) -> Self {
        Self {
            trait_ident,
            paths,
            protocol,
            module,
            docs: Vec::new(),
            generics: Generics::default(),
        }
    }

    /// Sets the trait's `#[doc]` attributes.
    #[must_use]
    pub fn with_docs(mut self, docs: Vec<syn::Attribute>) -> Self {
        self.docs = docs;
        self
    }

    /// Sets the trait's generic parameters, as the items beside the trait repeat them.
    #[must_use]
    pub fn with_generics(mut self, generics: Generics) -> Self {
        self.generics = generics;
        self
    }

    /// The generic parameters of the trait with their bounds and the `where` clause, for an item
    /// beside the trait, such as an impl on a marker. [`Generics::split_for_impl`] gives its parts:
    ///
    /// ```ignore
    /// let marker = cx.marker_ty(op)?;
    /// let (impl_generics, _, where_clause) = cx.generics().split_for_impl();
    ///
    /// quote!(impl #impl_generics Routed for #marker #where_clause {})
    /// ```
    ///
    /// The bounds are those the trait has, and the expansion adds none. A
    /// bound or a predicate that names `Self` is left out, since there is no `Self` of the trait
    /// there. They are empty for a trait that is not generic.
    ///
    /// An impl of a trait whose supertrait is `Operation` also needs the predicate
    /// `#marker: 'static`, since a parameter that no operation uses may have no such bound.
    #[must_use]
    pub fn generics(&self) -> &Generics {
        &self.generics
    }

    /// The trait with its own parameters as arguments, such as `Crud<T>`, or its bare name if it is
    /// not generic. Tokens inside the trait call an operation or a bridge as `<Self as Crud<T>>::..`.
    #[must_use]
    pub fn trait_path(&self) -> Path {
        let trait_ident = &self.trait_ident;
        let (_, ty_generics, _) = self.generics.split_for_impl();

        parse_quote!(#trait_ident #ty_generics)
    }

    /// The address of the implementation that a client calls, a `&'static str` expression for the
    /// body of a client method: the one the `impl` block gives, or the spec's id. The protocol forms
    /// the address of an operation from it when the call is made, as its server does from
    /// [`address_const_ident`](crate::methods::address_const_ident):
    ///
    /// ```ignore
    /// let address = cx.instance_address();
    /// let call = method.default_call(&quote!(&path));
    ///
    /// method.with_override_body(quote! {
    ///     let path = ::std::format!("{}.{}", #address, #name);
    ///
    ///     #call
    /// })
    /// ```
    ///
    /// The client's type gives it, so it resolves only in an `impl` with the parameters of
    /// [`spec_client_generics`](crate::client::spec_client_generics), as every client method of a spec
    /// is in.
    #[must_use]
    pub fn instance_address(&self) -> TokenStream {
        let instance = instance_param();
        let spec_instance = self.paths.core("spec::SpecInstance");

        quote!(<#instance as #spec_instance>::ADDRESS)
    }

    /// The marker type of the operation `op`, such as `ledger_api::RecordTx`, or `crud::Create<T>`
    /// with the parameters of a generic trait as arguments. It resolves in all tokens a protocol
    /// hands to the expansion, which are emitted beside the trait or inside it. Beside the trait the
    /// parameters are those of an item with [`generics`](Self::generics).
    ///
    /// The marker is in no scope under its bare name, so that an operation named `send` does not
    /// hide `Send` from the protocol's tokens.
    ///
    /// # Errors
    ///
    /// When the PascalCase form of the name is no identifier, as for `__` or `self_`.
    pub fn marker_ty(&self, op: &Ident) -> syn::Result<Type> {
        marker_ident(op).map(|marker| self.marker_named(&marker))
    }

    /// The marker type with the name `marker`, as [`marker_ty`](Self::marker_ty) gives it.
    pub(in crate::spec) fn marker_named(&self, marker: &Ident) -> Type {
        let module = &self.module;
        let (_, ty_generics, _) = self.generics.split_for_impl();

        parse_quote!(#module::#marker #ty_generics)
    }
}
