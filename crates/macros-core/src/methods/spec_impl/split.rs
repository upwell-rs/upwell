//! The pieces of a method with context parameters: the trait method with the signature of the
//! spec, the override of its call bridge, and the body as a method of a hidden trait.
//!
//! The hidden trait stands with the block in one `const _`. It extends the spec, and the spec is in
//! scope beside it, so `Self::Type` and `self.op()` mean in the body what they mean in the block as
//! it was written.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::ext::IdentExt as _;
use syn::{
    Attribute, Block, FnArg, Ident, ImplItem, ImplItemFn, ItemImpl, Path, PathArguments, Signature,
    TraitItemFn, Type, parse_quote,
};

use crate::attr::attrs_named;
use crate::paths::Paths;
use crate::spec::bridge_signature;

use super::classify::{ContextMethod, ResolvedParam};

#[cfg(test)]
mod tests;

/// The attributes that hold for the types of a signature as well as for the body, so that every
/// piece repeats them. `#[expect(..)]` stays with the body, since a second one would find nothing.
const REPEATED_ATTRS: [&str; 5] = ["cfg", "allow", "warn", "deny", "forbid"];

/// Where the split methods belong, and what their pieces name.
pub(super) struct SplitTarget<'a> {
    /// The path of the spec, as the block names it.
    pub(super) spec: &'a Path,
    /// The type of the call context.
    pub(super) call_context: &'a Type,
    /// The resolved crate roots.
    pub(super) paths: &'a Paths,
}

/// The items that `item` becomes when every method that `methods` describes, which are those with
/// context parameters, is split.
///
/// They are one `const _` with the block, the hidden trait of the bodies and the assertions of the
/// context parameters. It has the conditions and the lint levels of the block. Without such a
/// method the block is all there is, unchanged.
///
/// The lints allowed on the hidden trait are those about a signature that the spec chooses, which
/// Clippy does not report for an impl. Those allowed on its impl are about a body that awaits
/// nothing, since a split method must be `async`, and the name of that lint, which is a recent one.
pub(super) fn split(
    mut item: ItemImpl,
    methods: Vec<Option<ContextMethod>>,
    target: &SplitTarget<'_>,
) -> TokenStream {
    let spec = target.spec;
    let imported = without_arguments(spec);
    let mut bridges = Vec::new();
    let mut declarations = Vec::new();
    let mut bodies = Vec::new();
    let mut assertions = Vec::new();

    for (method, params) in context_methods(&mut item, methods) {
        let docs: Vec<Attribute> = method
            .attrs
            .extract_if(.., |attr| attr.path().is_ident("doc"))
            .collect();
        let split = SplitMethod::new(method, params);
        let written = std::mem::replace(method, split.trait_method(&docs, target));

        bridges.push(ImplItem::Fn(split.bridge(target.call_context)));
        declarations.push(split.declaration());
        assertions.extend(split.assertions());
        bodies.push(split.body(written));
    }

    if bodies.is_empty() {
        return item.into_token_stream();
    }

    const_block(
        item,
        &imported,
        spec,
        bridges,
        &declarations,
        &bodies,
        &assertions,
    )
}

/// The `const _` of a block with split methods: the hidden trait with its `declarations` and
/// `bodies`, `item` with the `bridges` added, and the `assertions`.
fn const_block(
    mut item: ItemImpl,
    imported: &Path,
    spec: &Path,
    bridges: Vec<ImplItem>,
    declarations: &[TraitItemFn],
    bodies: &[ImplItemFn],
    assertions: &[TokenStream],
) -> TokenStream {
    let block_attrs: Vec<Attribute> = item
        .attrs
        .extract_if(.., |attr| {
            is_repeated(attr) || attr.path().is_ident("expect")
        })
        .collect();
    let self_ty = &item.self_ty;

    item.items.extend(bridges);

    quote! {
        #(#block_attrs)*
        const _: () = {
            #[allow(unused_imports)]
            use #imported as _;

            #[allow(clippy::too_many_arguments, clippy::type_complexity)]
            trait __UpwellBodies: #spec {
                #(#declarations)*
            }

            #[allow(clippy::unknown_clippy_lints, clippy::unused_async_trait_impl)]
            impl __UpwellBodies for #self_ty {
                #(#bodies)*
            }

            #item

            #(#assertions)*
        };
    }
}

/// Gives every method of `item` that `methods` describes the signature of the spec and no body,
/// so that a rejected block still implements the spec.
pub(super) fn restore_signatures(item: &mut ItemImpl, methods: Vec<Option<ContextMethod>>) {
    for (method, params) in context_methods(item, methods) {
        method.sig = spec_signature(&method.sig, &params.spec).0;
        method.block = parse_quote!({ ::core::unreachable!() });
    }
}

/// The methods of `item` with context parameters, each with its parameters.
fn context_methods(
    item: &mut ItemImpl,
    methods: Vec<Option<ContextMethod>>,
) -> impl Iterator<Item = (&mut ImplItemFn, ContextMethod)> {
    item.items
        .iter_mut()
        .zip(methods)
        .filter_map(|(item, params)| match item {
            ImplItem::Fn(method) => params.map(|params| (method, params)),
            _ => None,
        })
}

/// A method with context parameters, as its pieces need it.
struct SplitMethod {
    /// The parameters it was written with.
    params: ContextMethod,
    /// The attributes that every piece repeats.
    attrs: Vec<Attribute>,
    /// Its signature in the spec, with generated names.
    sig: Signature,
    /// The names of the spec's parameters in `sig`.
    args: Vec<Ident>,
    /// The names of the resolved context parameters.
    values: Vec<Ident>,
    /// The name of the method of the hidden trait.
    body_ident: Ident,
}

impl SplitMethod {
    fn new(method: &ImplItemFn, params: ContextMethod) -> Self {
        let (sig, args) = spec_signature(&method.sig, &params.spec);
        let op = &sig.ident;

        Self {
            attrs: method
                .attrs
                .iter()
                .filter(|attr| is_repeated(attr))
                .cloned()
                .collect(),
            args,
            values: numbered("__upwell_context", params.context.len()),
            body_ident: format_ident!("__upwell_impl_{}", op.unraw(), span = op.span()),
            sig,
            params,
        }
    }

    /// The method of the trait, with the docs and the signature the spec's caller sees. It resolves
    /// the context parameters from the ambient invocation and calls the body.
    fn trait_method(&self, docs: &[Attribute], target: &SplitTarget<'_>) -> ImplItemFn {
        let Self { attrs, sig, .. } = self;
        let operation = operation_name(target.spec, &sig.ident);
        let names: Vec<&String> = self
            .params
            .context
            .iter()
            .flat_map(|param| &param.names)
            .collect();
        let direct_call_failed = target.paths.core("context::direct_call_failed");
        let block = self.resolved_call(|param| {
            let resolved = &param.from_ambient;

            quote! {
                match #resolved {
                    ::core::result::Result::Ok(value) => value,
                    ::core::result::Result::Err(error) => {
                        #direct_call_failed(#operation, &[#(#names),*], &error)
                    }
                }
            }
        });

        parse_quote!(#(#docs)* #(#attrs)* #sig #block)
    }

    /// The override of the call bridge, which a route calls with the call context. It resolves the
    /// context parameters from that and calls the body.
    fn bridge(&self, call_context: &Type) -> ImplItemFn {
        let attrs = &self.attrs;
        let sig = bridge_signature(self.sig.clone(), call_context);
        let block = self.resolved_call(|param| &param.from_call);

        parse_quote!(#(#attrs)* #[doc(hidden)] #sig #block)
    }

    /// The body's method as the hidden trait declares it, where a parameter cannot be a pattern.
    fn declaration(&self) -> TraitItemFn {
        let attrs = &self.attrs;
        let mut sig = self.sig.clone();
        let context = self.values.iter().zip(&self.params.context);

        sig.ident = self.body_ident.clone();
        sig.inputs.extend(context.map(|(name, param)| -> FnArg {
            let ty = &param.arg.ty;

            parse_quote!(#name: #ty)
        }));

        parse_quote!(#(#attrs)* #sig;)
    }

    /// The assertion of each context parameter that has one, under the conditions of the method.
    fn assertions(&self) -> impl Iterator<Item = TokenStream> {
        let cfgs = attrs_named(&self.attrs, "cfg");

        self.params
            .context
            .iter()
            .map(|param| &param.assertion)
            .filter(|assertion| !assertion.items.is_empty())
            .map(move |assertion| {
                quote! {
                    #(#cfgs)*
                    const _: () = { #assertion };
                }
            })
    }

    /// The method as it was `written`, under its hidden name and with the context parameters as the
    /// protocol gave them back.
    fn body(self, mut written: ImplItemFn) -> ImplItemFn {
        let context = self.params.context.into_iter();

        written.sig.ident = self.body_ident;
        written.sig.inputs = std::mem::take(&mut written.sig.inputs)
            .into_iter()
            .take(1 + self.params.spec.len())
            .chain(context.map(|param| FnArg::Typed(param.arg)))
            .collect();

        written
    }

    /// A block that resolves each context parameter with `resolve`, in order, and calls the body.
    fn resolved_call<'a, T: ToTokens>(&'a self, resolve: impl Fn(&'a ResolvedParam) -> T) -> Block {
        let Self {
            args,
            values,
            body_ident,
            ..
        } = self;
        let resolved = self.params.context.iter().map(resolve);

        parse_quote!({
            #(let #values = #resolved;)*

            <Self as __UpwellBodies>::#body_ident(self #(, #args)* #(, #values)*).await
        })
    }
}

/// `sig` with only the parameters of the spec, whose types are `types`, and the names it gives
/// them. The names are generated, since an implementation may write any pattern, and so that none
/// hides a name the protocol's tokens use.
fn spec_signature(sig: &Signature, types: &[Type]) -> (Signature, Vec<Ident>) {
    let names = numbered("__upwell_arg", types.len());
    let mut sig = sig.clone();

    sig.inputs = sig
        .inputs
        .into_iter()
        .filter(|arg| matches!(arg, FnArg::Receiver(_)))
        .chain(
            names
                .iter()
                .zip(types)
                .map(|(name, ty)| parse_quote!(#name: #ty)),
        )
        .collect();

    (sig, names)
}

/// The names `<prefix>0`, `<prefix>1` and so on, `count` of them.
fn numbered(prefix: &str, count: usize) -> Vec<Ident> {
    (0..count)
        .map(|index| format_ident!("{prefix}{index}"))
        .collect()
}

/// `path` as a `use` declaration can name it, without the generic arguments of its last segment.
fn without_arguments(path: &Path) -> Path {
    let mut path = path.clone();

    if let Some(last) = path.segments.last_mut() {
        last.arguments = PathArguments::None;
    }

    path
}

/// `Spec::op`, for the message of a failed direct call.
fn operation_name(spec: &Path, op: &Ident) -> String {
    let spec = spec
        .segments
        .last()
        .map(|segment| segment.ident.unraw().to_string())
        .unwrap_or_default();

    format!("{spec}::{}", op.unraw())
}

/// Whether every piece repeats `attr`.
fn is_repeated(attr: &Attribute) -> bool {
    REPEATED_ATTRS.iter().any(|name| attr.path().is_ident(name))
}
