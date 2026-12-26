use quote::ToTokens;
use syn::{Item, PatType, parse_quote};

use super::*;
use crate::catalog::submissions;
use crate::client::ClientMethod;
use crate::extend::{NoExt, ParseItem, ParseKeyed, ParseMethod};
use crate::methods::spec_impl::check::spec_checks;
use crate::methods::{self, ContextParam, ContextResolution, SpecImplProtocol};

/// The message about a generic block.
const GENERIC_IMPL: &str = "a spec impl cannot be generic, since it is registered for one type; \
                            write one impl for each type";

/// A protocol that registers a spec impl with one item and takes a `#[context]` parameter for a
/// context parameter, which it asserts with one item. The marker has no arguments.
///
/// Its phases for an inherent block fail, since a trait impl must not run them.
#[derive(Default)]
pub(in crate::methods::spec_impl) struct Rpcs;

impl ToTokens for Rpcs {
    fn to_tokens(&self, _tokens: &mut TokenStream) {
        panic!("a trait impl has none of the inherent output");
    }
}

impl ParseKeyed for Rpcs {}

impl ParseItem<ItemImpl> for Rpcs {
    fn parse_item(&mut self, item: &ItemImpl, _paths: &Paths) -> syn::Result<()> {
        Err(syn::Error::new_spanned(item, "an inherent phase ran"))
    }
}

impl ParseMethod for Rpcs {
    fn parse_method(&mut self, method: &mut syn::ImplItemFn) -> syn::Result<Option<ClientMethod>> {
        Err(syn::Error::new_spanned(method, "an inherent phase ran"))
    }
}

impl ParseSpecImpl for Rpcs {
    fn spec_impl(&mut self, _item: &ItemImpl, _paths: &Paths) -> syn::Result<SpecImplProtocol> {
        Ok(SpecImplProtocol::new(
            parse_quote!("rpc"),
            parse_quote!(RpcCall),
            quote!(register!(ROUTES);),
        ))
    }

    fn context_param(
        &mut self,
        arg: &PatType,
        _paths: &Paths,
    ) -> syn::Result<Option<ContextParam>> {
        let mut arg = arg.clone();
        let Some(marker) = arg.attrs.pop_if(|attr| attr.path().is_ident("context")) else {
            return Ok(None);
        };
        let ty = &arg.ty;
        let assertion = quote!(assert_provided!(#ty););
        let resolution = ContextResolution {
            from_call: quote!(cx.get::<#ty>().await),
            from_ambient: quote!(current::<#ty>().await),
        };

        marker.meta.require_path_only()?;

        Ok(Some(
            ContextParam::new(arg, resolution).with_assertion(assertion),
        ))
    }
}

/// A protocol whose registration is no item.
#[derive(Default)]
struct Malformed;

impl ToTokens for Malformed {
    fn to_tokens(&self, _tokens: &mut TokenStream) {}
}

impl ParseKeyed for Malformed {}

impl ParseItem<ItemImpl> for Malformed {}

impl ParseMethod for Malformed {}

impl ParseSpecImpl for Malformed {
    fn spec_impl(&mut self, _item: &ItemImpl, _paths: &Paths) -> syn::Result<SpecImplProtocol> {
        Ok(SpecImplProtocol::new(
            parse_quote!("rpc"),
            parse_quote!(RpcCall),
            quote!(1 + 1),
        ))
    }
}

/// A block with a required operation.
fn ledger() -> ItemImpl {
    parse_quote! {
        impl specs::LedgerApi for self::Ledger {
            async fn record(&self, amount: u32) -> u32 {
                amount
            }
        }
    }
}

/// The checks of the spec of [`ledger`].
fn ledger_checks() -> TokenStream {
    spec_checks(
        &parse_quote!(specs::LedgerApi),
        &parse_quote!(self::Ledger),
        &parse_quote!("rpc"),
        &Paths::upwell(),
    )
    .items
}

/// The expansion of `item` with the arguments `args`.
fn expansion<Ext>(args: MethodArgs<Ext>, item: ItemImpl) -> TokenStream
where
    Ext: ParseItem<ItemImpl> + ParseMethod + ParseSpecImpl + ToTokens,
{
    methods::expand(args, item, &Paths::upwell()).expect("diagnostics are emitted with the item")
}

/// Checks that `expanded` is the block `kept` after one diagnostic per message of `messages`, in
/// order, and nothing else.
fn assert_rejected(expanded: TokenStream, messages: &[&str], kept: &ItemImpl) {
    let file: syn::File = syn::parse2(expanded).expect("the expansion is a sequence of items");
    let (last, errors) = file.items.split_last().expect("the block is kept");
    let errors: Vec<String> = errors
        .iter()
        .map(|item| match item {
            Item::Macro(item) => item
                .mac
                .parse_body::<syn::LitStr>()
                .expect("a diagnostic has a message")
                .value(),
            _ => panic!("only diagnostics stand before the block"),
        })
        .collect();

    assert_eq!(errors, messages);
    assert_eq!(
        last.to_token_stream().to_string(),
        kept.to_token_stream().to_string()
    );
}

#[cfg(not(feature = "tooling"))]
#[test]
fn a_block_is_kept_and_registered_with_the_protocol() {
    let item = ledger();
    let checks = ledger_checks();
    let expected = quote! {
        #[cfg(not(target_family = "wasm"))]
        #item

        #[cfg(not(target_family = "wasm"))]
        #[allow(deprecated)]
        const _: () = {
            #checks

            #[allow(dead_code)]
            const __UPWELL_ADDRESS: &'static str = __UPWELL_SPEC.id;

            register!(ROUTES);
        };
    };

    let expanded = expansion(MethodArgs::<Rpcs>::default(), ledger());

    assert_eq!(expanded.to_string(), expected.to_string());
}

#[cfg(feature = "tooling")]
#[test]
fn a_block_is_kept_registered_with_the_protocol_and_catalogued() {
    let paths = Paths::upwell();
    let item = ledger();
    let checks = ledger_checks();
    let entry = crate::catalog::catalog_entry(
        &quote!(self::Ledger),
        "Ledger",
        &quote!(&__UPWELL_SPEC_IMPL),
        proc_macro2::Span::call_site(),
        &paths,
    );
    let source = crate::source::item_source(proc_macro2::Span::call_site(), "Ledger", &paths);
    let expected = quote! {
        #[cfg(not(target_family = "wasm"))]
        #item

        #[cfg(not(target_family = "wasm"))]
        #[allow(deprecated)]
        const _: () = {
            #checks

            #[allow(dead_code)]
            const __UPWELL_ADDRESS: &'static str = __UPWELL_SPEC.id;

            register!(ROUTES);

            const __UPWELL_SPEC_IMPL: ::upwell::SpecImplDescriptor =
                ::upwell::SpecImplDescriptor::new(
                    __UPWELL_SPEC,
                    ::upwell::TypeDescriptor::of::<self::Ledger>("Ledger"),
                )
                .with_address(__UPWELL_ADDRESS)
                .with_source(#source);

            #entry
        };
    };

    let expanded = expansion(MethodArgs::<Rpcs>::default(), ledger());

    assert_eq!(expanded.to_string(), expected.to_string());
}

#[test]
fn the_registration_has_the_address_the_protocol_gives() {
    let protocol = SpecImplProtocol::new(
        parse_quote!("rpc"),
        parse_quote!(RpcCall),
        quote!(register!(ROUTES);),
    )
    .with_address(parse_quote!(super::USERS));
    let spec = parse_quote!(specs::LedgerApi);
    let items = register::items(&spec, &ledger(), &[], &protocol, &Paths::upwell())
        .expect("the block is registered")
        .to_string();
    let expected = quote! {
        const __UPWELL_ADDRESS: &'static str = super::USERS;

        register!(ROUTES);
    };

    assert!(items.contains(&expected.to_string()), "{items}");
}

#[test]
fn the_registration_repeats_the_conditions_of_the_block_and_allows_a_deprecated_spec() {
    let mut item = ledger();

    item.attrs.push(parse_quote!(#[cfg(unix)]));

    let expanded = expansion(MethodArgs::<Rpcs>::default(), item);
    let file: syn::File = syn::parse2(expanded).expect("the expansion is a sequence of items");
    let Some(Item::Const(registration)) = file.items.last() else {
        panic!("the registration is one constant");
    };
    let conditions: Vec<String> = registration
        .attrs
        .iter()
        .map(|attr| attr.to_token_stream().to_string())
        .collect();
    let expected = [
        quote!(#[cfg(not(target_family = "wasm"))]),
        quote!(#[cfg(unix)]),
        quote!(#[allow(deprecated)]),
    ]
    .map(|it| it.to_string());

    assert_eq!(conditions, expected);
}

#[test]
fn a_method_with_a_marker_of_an_inherent_block_is_rejected_at_each_marker() {
    let item = parse_quote! {
        impl specs::LedgerApi for self::Ledger {
            #[init]
            fn open() -> Self { Self }

            async fn record(&self, amount: u32) -> u32 {
                amount
            }

            #[replace]
            fn carry() -> Self { Self }

            #[transition]
            fn pick() {}

            #[hot_update]
            fn update() {}

            #[hook(Startup)]
            async fn load(&self) {}
        }
    };
    let messages = ["init", "replace", "transition", "hot_update", "hook"].map(|marker| {
        format!(
            "a spec impl holds only the methods of the spec; move the `#[{marker}]` method to an \
             inherent impl block"
        )
    });

    let expanded = expansion(MethodArgs::<Rpcs>::default(), item);

    assert_eq!(submissions(&expanded.to_string()), 0);
    assert_rejected(
        expanded,
        &messages.each_ref().map(String::as_str),
        &ledger(),
    );
}

#[test]
fn a_rejected_block_reports_everything_and_keeps_the_signatures_of_the_spec() {
    let item = parse_quote! {
        impl<T> specs::LedgerApi for Ledger<T> {
            #[hook(Startup)]
            async fn load(&self) {}

            async fn record(&self, #[context] audit: Audit, (left, right): (u32, u32)) -> u32 {
                left + right
            }

            async fn check(&self, #[context] audit: Audit) -> bool {
                true
            }
        }
    };
    let kept = parse_quote! {
        impl<T> specs::LedgerApi for Ledger<T> {
            async fn record(&self, __upwell_arg0: (u32, u32)) -> u32 {
                ::core::unreachable!()
            }

            async fn check(&self) -> bool {
                ::core::unreachable!()
            }
        }
    };

    let expanded = expansion(MethodArgs::<Rpcs>::default(), item);

    assert_rejected(
        expanded,
        &[
            GENERIC_IMPL,
            "a context parameter must come after every parameter of the spec",
            "a spec impl holds only the methods of the spec; move the `#[hook]` method to an \
             inherent impl block",
        ],
        &kept,
    );
}

#[test]
fn a_generic_block_is_rejected() {
    let item: ItemImpl = parse_quote!(
        impl<T> LedgerApi for Ledger<T> {}
    );

    let expanded = expansion(MethodArgs::<Rpcs>::default(), item.clone());

    assert_rejected(expanded, &[GENERIC_IMPL], &item);
}

#[test]
fn a_factory_slice_is_rejected() {
    let args: MethodArgs<Rpcs> = parse_quote!(factory_slice = LedgerFactories);

    let expanded = expansion(args, ledger());

    assert_rejected(
        expanded,
        &["`factory_slice` has no use on a spec impl, which has no factories or hooks"],
        &ledger(),
    );
}

#[test]
fn a_registration_that_is_no_item_is_an_error() {
    let expanded = expansion(MethodArgs::<Malformed>::default(), ledger());

    assert!(expanded.to_string().contains("compile_error"));
}

#[test]
fn the_base_macro_rejects_a_trait_impl_and_each_misplaced_marker() {
    let mut item = ledger();

    item.items.push(parse_quote! {
        #[hook(Startup)]
        async fn load(&self) {}
    });

    let expanded = expansion(MethodArgs::<NoExt>::default(), item);

    assert_rejected(
        expanded,
        &[
            "`#[methods]` does not accept a trait impl",
            "a spec impl holds only the methods of the spec; move the `#[hook]` method to an \
             inherent impl block",
        ],
        &ledger(),
    );
}
