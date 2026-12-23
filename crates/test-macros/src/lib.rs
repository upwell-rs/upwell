//! The macros of the test protocol in `upwell_test_utils::protocol::spec`.
//!
//! They use only the public seam of `upwell-macros-core`, as the macro crate of a real protocol
//! does, so they show that the seam is enough to write one.

extern crate proc_macro;

mod spec;

use proc_macro::TokenStream;
use syn::ItemTrait;
use upwell_macros_core::extend::{NoExt, ParseKeyed};
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{ParseSpecMethod, SpecArgs};

/// Lowers a service trait for the test protocol. Every `async fn` is a unary operation.
#[proc_macro_attribute]
pub fn test_spec(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_spec::<spec::TestSpec>(attr, item)
}

/// The spec macro without a protocol, which rejects every trait.
#[proc_macro_attribute]
pub fn protocol_less_spec(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_spec::<NoExt>(attr, item)
}

/// Parses the arguments and the trait, and expands them for the protocol `Ext`.
fn expand_spec<Ext>(attr: TokenStream, item: TokenStream) -> TokenStream
where
    Ext: ParseKeyed + ParseSpecMethod,
{
    let args = match syn::parse::<SpecArgs<Ext>>(attr) {
        Ok(args) => args,
        Err(error) => return error.into_compile_error().into(),
    };
    let paths = args.paths(Paths::new(
        syn::parse_quote!(::upwell),
        syn::parse_quote!(::upwell_test_utils::protocol::spec),
    ));

    upwell_macros_core::run::<ItemTrait, _>(item.into(), |item| {
        upwell_macros_core::spec::expand(args, item, &paths)
    })
    .into()
}
