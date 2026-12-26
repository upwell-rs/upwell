//! What a protocol is told about the spec trait.

use syn::{Ident, Path, parse_quote};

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
}

impl SpecContext {
    /// Describes the spec trait `trait_ident` of the protocol `protocol`, whose markers are in
    /// the module `module`. The spec expansion calls this, and so does a protocol crate that
    /// tests its
    /// [`ParseSpecMethod::parse_spec_method`](super::ParseSpecMethod::parse_spec_method).
    ///
    /// There are no `#[doc]` attributes.
    #[must_use]
    pub fn new(trait_ident: Ident, paths: Paths, protocol: SpecProtocol, module: Ident) -> Self {
        Self {
            trait_ident,
            paths,
            protocol,
            module,
            docs: Vec::new(),
        }
    }

    /// Sets the trait's `#[doc]` attributes.
    #[must_use]
    pub fn with_docs(mut self, docs: Vec<syn::Attribute>) -> Self {
        self.docs = docs;
        self
    }

    /// The path of the marker type of the operation `op`, such as `ledger_api::RecordTx`. It
    /// resolves in all tokens a protocol hands to the expansion, which are emitted beside the
    /// trait or inside it.
    ///
    /// The marker is in no scope under its bare name, so that an operation named `send` does not
    /// hide `Send` from the protocol's tokens.
    ///
    /// # Errors
    ///
    /// When the PascalCase form of the name is no identifier, as for `__` or `self_`.
    pub fn marker_path(&self, op: &Ident) -> syn::Result<Path> {
        let module = &self.module;
        let marker = marker_ident(op)?;

        Ok(parse_quote!(#module::#marker))
    }
}
