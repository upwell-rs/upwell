//! The macros of the test protocol in `upwell_test_utils::protocol::spec`.
//!
//! They use only the public seam of `upwell-macros-core`, as the macro crate of a real protocol
//! does, so they show that the seam is enough to write one.

extern crate proc_macro;

mod client;
mod handlers;
mod markers;
mod spec;

use proc_macro::TokenStream;
use syn::parse::Parse;
use syn::{ItemImpl, ItemTrait};
use upwell_macros_core::extend::{NoExt, ParseKeyed};
use upwell_macros_core::methods::MethodArgs;
use upwell_macros_core::paths::Paths;
use upwell_macros_core::spec::{ParseSpecMethod, SpecArgs};

/// Lowers a service trait, which may be generic, for the test protocol. A method marked `#[op]`,
/// `#[shape(..)]`, `#[audited]`, `#[tagged]` or `#[server_only]` is an operation, and every other
/// one is left as it is written.
#[proc_macro_attribute]
pub fn test_spec(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_spec::<spec::TestSpec>(attr, item)
}

/// The spec macro without a protocol, which rejects every trait.
#[proc_macro_attribute]
pub fn protocol_less_spec(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_spec::<NoExt>(attr, item)
}

/// Registers an `impl Spec for T` block with the test protocol, for a trait that `#[test_spec]`
/// lowered. `id = ".."` gives the implementation an address of its own; without one it has the id of
/// the spec. `client = <vis> Name`, an argument of the core, generates the client that calls that
/// address. On an inherent block the macro does what `#[methods]` does.
#[proc_macro_attribute]
pub fn test_handlers(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand::<MethodArgs<handlers::TestHandlers>, ItemImpl>(attr, item, |args, item| {
        let paths = args.paths(test_paths());

        upwell_macros_core::methods::expand(args, item, &paths)
    })
}

/// Expands the spec trait `item` for the protocol `Ext`.
fn expand_spec<Ext>(attr: TokenStream, item: TokenStream) -> TokenStream
where
    Ext: ParseKeyed + ParseSpecMethod,
{
    expand::<SpecArgs<Ext>, ItemTrait>(attr, item, |args, item| {
        let paths = args.paths(test_paths());

        upwell_macros_core::spec::expand(args, item, &paths)
    })
}

/// The crate roots of the test protocol.
fn test_paths() -> Paths {
    Paths::new(
        syn::parse_quote!(::upwell),
        syn::parse_quote!(::upwell_test_utils::protocol::spec),
    )
}

/// Parses the arguments and the item, and expands them with `expand`.
fn expand<Args, Item>(
    attr: TokenStream,
    item: TokenStream,
    expand: impl FnOnce(Args, Item) -> syn::Result<proc_macro2::TokenStream>,
) -> TokenStream
where
    Args: Parse,
    Item: Parse,
{
    match syn::parse::<Args>(attr) {
        Ok(args) => {
            upwell_macros_core::run::<Item, _>(item.into(), |item| expand(args, item)).into()
        }
        Err(error) => error.into_compile_error().into(),
    }
}
