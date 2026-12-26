//! The static descriptor of a spec, as the tokens of a `SpecDescriptor` expression.

use heck::ToSnakeCase as _;
use proc_macro2::TokenStream;
use quote::quote;
use syn::ext::IdentExt as _;
use syn::{ItemTrait, LitStr, Path};

use crate::paths::Paths;

use super::operation::ClaimedOp;
use super::supertraits::without_arguments;
use super::{SpecArgs, SpecContext, SpecShape};

#[cfg(test)]
mod tests;

/// What a spec says about itself, apart from its protocol and its operations.
pub(super) struct SpecIdentity {
    /// The spec's identifier.
    pub(super) id: LitStr,
    /// The spec's version.
    pub(super) version: LitStr,
    /// The spec's name.
    pub(super) name: LitStr,
    /// The specs this spec extends, as `extends(..)` writes them.
    pub(super) extends: Vec<Path>,
}

impl SpecIdentity {
    /// The identity of the spec `item`, which takes the `id`, `version`, `name` and `extends`
    /// arguments out of `args`. Without them the id is the trait's name in snake case, the
    /// version is `"1"`, the name is the trait's name and no spec is extended.
    pub(super) fn from_args<Ext>(args: &mut SpecArgs<Ext>, item: &ItemTrait) -> Self {
        let trait_name = item.ident.unraw().to_string();
        let span = item.ident.span();
        let id = args
            .id
            .take()
            .unwrap_or_else(|| LitStr::new(&trait_name.to_snake_case(), span));
        let version = args
            .version
            .take()
            .unwrap_or_else(|| LitStr::new("1", span));
        let name = args
            .name
            .take()
            .unwrap_or_else(|| LitStr::new(&trait_name, span));
        let extends = std::mem::take(&mut args.extends);

        Self {
            id,
            version,
            name,
            extends,
        }
    }
}

/// The `upwell_spec::Shape` variant of `shape`.
pub(super) fn shape_path(shape: SpecShape, paths: &Paths) -> Path {
    let variant = match shape {
        SpecShape::Unary => "Unary",
        SpecShape::ServerStreaming => "ServerStreaming",
        SpecShape::ClientStreaming => "ClientStreaming",
        SpecShape::Bidi => "Bidi",
        SpecShape::Message => "Message",
    };

    paths.core(&format!("spec::Shape::{variant}"))
}

/// The descriptor expression of the spec `identity` with the operations `ops`.
///
/// The crate name and version are read from the environment of the crate that expands the
/// expression, which is the spec crate. An extended spec is named by the hidden constant that
/// has its trait's path, without the arguments of a generic one, so the expression resolves only
/// where the spec trait is written.
pub(super) fn descriptor(
    identity: &SpecIdentity,
    ops: &[ClaimedOp],
    cx: &SpecContext,
) -> TokenStream {
    let descriptor = cx.paths.core("spec::SpecDescriptor");
    let op_descriptor = cx.paths.core("spec::OpDescriptor");
    let protocol = &cx.protocol.name;
    let SpecIdentity {
        id,
        version,
        name,
        extends,
    } = identity;
    let extends = extends.iter().map(without_arguments);
    let ops = ops.iter().map(|op| {
        let cfgs = &op.cfgs;
        let op_name = op.name();
        let shape = shape_path(op.op.shape, &cx.paths);

        quote!(#(#cfgs)* #op_descriptor::new(#op_name, #shape))
    });

    quote! {
        #descriptor::new(#id)
            .version(#version)
            .name(#name)
            .protocol(#protocol)
            .defined_in(
                ::core::env!("CARGO_PKG_NAME"),
                ::core::env!("CARGO_PKG_VERSION"),
            )
            .ops(&[#(#ops),*])
            .extends(&[#(#extends),*])
    }
}
