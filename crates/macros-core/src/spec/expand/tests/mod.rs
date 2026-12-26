use quote::ToTokens;
use syn::parse::ParseStream;
use syn::{TraitItemFn, parse_quote};

use super::*;
use crate::attr::parse_value;
use crate::extend::NoExt;
use crate::spec::extend::tests::{record_client, rpc_protocol, unit_types};
use crate::spec::{SpecOp, SpecProtocol, SpecShape};

mod descriptor;
mod extends;
mod generics;
mod lowering;
mod markers;
mod protocol;

/// A protocol whose operations are marked `#[op]` or `#[get(..)]`. It refuses a method without a
/// marker, and puts what it was told about the trait into the route. The codec is an argument of
/// its own.
#[derive(Default)]
struct Marked {
    asked: usize,
    codec: Option<syn::Path>,
    spec: Option<syn::Ident>,
}

impl ToTokens for Marked {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Marked {
    fn parse_keyed(&mut self, key: &syn::Ident, input: ParseStream) -> syn::Result<bool> {
        if key != "default_codec" {
            return Ok(false);
        }

        self.codec = Some(parse_value(input)?);

        Ok(true)
    }
}

impl ParseSpecMethod for Marked {
    fn spec_context(&mut self, item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        self.spec = Some(item.ident.clone());

        Ok(rpc_protocol().with_markers(&["op", "get"]))
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        cx: &SpecContext,
    ) -> syn::Result<SpecOp> {
        let before = method.attrs.len();
        let asked = self.asked;
        let codec = &self.codec;
        let docs = &cx.docs;
        let spec = &self.spec;

        method
            .attrs
            .retain(|attr| !attr.path().is_ident("op") && !attr.path().is_ident("get"));
        self.asked += 1;

        if method.attrs.len() == before {
            return Err(syn::Error::new_spanned(
                &method.sig.ident,
                "the protocol was offered a method without a marker",
            ));
        }

        Ok(SpecOp::new(SpecShape::Unary, unit_types())
            .with_client(record_client())
            .with_route(quote!(Route(#asked, stringify!(#spec #codec #(#docs)*)))))
    }
}

/// A protocol whose registration constant has the name of the descriptor's.
#[derive(Default)]
struct Reserved;

impl ToTokens for Reserved {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Reserved {}

impl ParseSpecMethod for Reserved {
    fn spec_context(&mut self, _item: &ItemTrait, _paths: &Paths) -> syn::Result<SpecProtocol> {
        let mut protocol = rpc_protocol();

        protocol.registration_ident = parse_quote!(SPEC);

        Ok(protocol)
    }

    fn parse_spec_method(
        &mut self,
        method: &mut TraitItemFn,
        _cx: &SpecContext,
    ) -> syn::Result<SpecOp> {
        Err(syn::Error::new_spanned(method, "there are no markers"))
    }
}

/// Expands `item` for [`Marked`] with `args`, and returns the lowered trait.
fn expanded(args: TokenStream, item: ItemTrait) -> syn::Result<ItemTrait> {
    let args: SpecArgs<Marked> = syn::parse2(args)?;
    let file: syn::File = syn::parse2(expand(args, item, &Paths::upwell())?)?;

    file.items
        .into_iter()
        .find_map(|item| match item {
            syn::Item::Trait(item) => Some(item),
            _ => None,
        })
        .ok_or_else(|| syn::Error::new(proc_macro2::Span::call_site(), "no trait"))
}

/// Expands `item` for [`Marked`] with `args`, and returns all emitted items as text.
fn expansion(args: TokenStream, item: ItemTrait) -> String {
    let args: SpecArgs<Marked> = syn::parse2(args).expect("the arguments parse");

    expand(args, item, &Paths::upwell())
        .expect("the spec expands")
        .to_string()
}

fn rejection(args: TokenStream, item: ItemTrait) -> String {
    match expanded(args, item) {
        Ok(_) => panic!("the spec unexpectedly expanded"),
        Err(error) => error.to_string(),
    }
}

/// The names of the methods of `item`.
fn method_names(item: &ItemTrait) -> Vec<String> {
    item.items
        .iter()
        .filter_map(|item| match item {
            TraitItem::Fn(method) => Some(method.sig.ident.to_string()),
            _ => None,
        })
        .collect()
}
