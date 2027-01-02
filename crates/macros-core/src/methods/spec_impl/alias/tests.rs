use quote::ToTokens as _;
use syn::{Item, parse_quote};

use super::*;
use crate::methods::spec_impl::expand::tests::{Rpcs, expansion, ledger};
use crate::methods::{self, MethodArgs};

/// The instance and the alias of the implementation `item` at `address`, for the arguments `args`.
fn alias(
    args: &MethodArgs,
    item: &ItemImpl,
    address: Option<&Expr>,
) -> syn::Result<Option<ClientAlias>> {
    let (_, spec, _) = item.trait_.as_ref().expect("the block implements a trait");

    client_alias(args.client.as_ref(), spec, item, address, &Paths::upwell())
}

/// The names of the items of `tokens` that are types.
fn types(tokens: TokenStream) -> Vec<String> {
    let file: syn::File = syn::parse2(tokens).expect("the expansion is a sequence of items");

    file.items
        .iter()
        .filter_map(|item| match item {
            Item::Struct(item) => Some(item.ident.to_string()),
            Item::Type(item) => Some(item.ident.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_client_of_a_generic_spec_calls_the_address_of_the_protocol() {
    let args = parse_quote!(client = pub UserClient);
    let item = parse_quote!(
        impl specs::Crud<User, 4> for Users {}
    );
    let address = parse_quote!(super::USERS);
    let expected = quote! {
        #[doc = " The implementation that `UserClient` calls."]
        #[doc(hidden)]
        #[allow(dead_code, non_camel_case_types)]
        pub struct __UpwellUserClientInstance;

        #[allow(deprecated)]
        const _: () = {
            const __UPWELL_ADDRESS: &'static str = super::USERS;

            impl ::upwell::spec::SpecInstance for __UpwellUserClientInstance {
                const SPEC: &'static ::upwell::spec::SpecDescriptor = specs::Crud;
                const ADDRESS: &'static str = __UPWELL_ADDRESS;
            }
        };

        #[deny(unexpected_cfgs)]
        const _: () = {
            #[cfg(feature = "server")]
            const _: () = ();
            #[cfg(feature = "client")]
            const _: () = ();
        };

        #[cfg(feature = "client")]
        #[doc = " The client of the implementation of the spec `specs::Crud<User,4>` in this module, which calls its operations over a transport."]
        #[allow(dead_code, deprecated)]
        pub type UserClient<__UpwellTransport, __UpwellHolder = __UpwellTransport> =
            specs::CrudClientAt<
                User,
                4,
                __UpwellUserClientInstance,
                __UpwellTransport,
                __UpwellHolder
            >;
    };

    let client = alias(&args, &item, Some(&address))
        .expect("the client is valid")
        .expect("there is a client");

    assert_eq!(client.items.to_string(), expected.to_string());
    assert_eq!(
        client.address.to_token_stream().to_string(),
        quote!(<__UpwellUserClientInstance as ::upwell::spec::SpecInstance>::ADDRESS).to_string()
    );
}

#[test]
fn an_implementation_without_an_address_leaves_it_to_the_instance() {
    let args = parse_quote!(client = r#LedgerClient);
    let expected = quote! {
        impl ::upwell::spec::SpecInstance for __UpwellLedgerClientInstance {
            const SPEC: &'static ::upwell::spec::SpecDescriptor = specs::LedgerApi;
        }
    };

    let client = alias(&args, &ledger(), None)
        .expect("the client is valid")
        .expect("there is a client");
    let items = client.items.to_string();

    assert!(items.contains(&expected.to_string()), "{items}");
}

#[test]
fn there_is_no_client_without_a_name_or_for_a_generic_block() {
    let generic = parse_quote!(
        impl<T> Crud<T> for Store<T> {}
    );
    let unnamed = alias(&MethodArgs::default(), &ledger(), None);
    let of_generic = alias(&parse_quote!(client = StoreClient), &generic, None);

    assert!(unnamed.expect("nothing is wrong").is_none());
    assert!(
        of_generic
            .expect("the block is rejected elsewhere")
            .is_none()
    );
}

#[test]
fn an_argument_that_names_self_is_rejected() {
    let args = parse_quote!(client = UserClient);
    let item = parse_quote!(
        impl Crud<Vec<Self>> for User {}
    );
    let error = alias(&args, &item, None)
        .err()
        .expect("the argument is rejected");

    assert_eq!(
        error.to_string(),
        "the client of an implementation is named outside the `impl` block and cannot use `Self`; \
         write the type instead"
    );
}

#[test]
fn the_registration_reads_the_address_of_the_instance() {
    let args: MethodArgs<Rpcs> = parse_quote!(client = LedgerClient);
    let expected = quote! {
        const __UPWELL_ADDRESS: &'static str =
            <__UpwellLedgerClientInstance as ::upwell::spec::SpecInstance>::ADDRESS;
    };

    let expanded = expansion(args, ledger()).to_string();

    assert!(expanded.contains(&expected.to_string()), "{expanded}");
}

/// The features that the items of `expanded` are gated on, `None` for an item without such a gate.
fn features(expanded: TokenStream) -> Vec<Option<String>> {
    let file: syn::File = syn::parse2(expanded).expect("the expansion is a sequence of items");

    file.items
        .iter()
        .map(|item| {
            let attrs = match item {
                Item::Impl(item) => &item.attrs,
                Item::Const(item) => &item.attrs,
                Item::Struct(item) => &item.attrs,
                Item::Type(item) => &item.attrs,
                _ => panic!("no other item is generated"),
            };

            attrs
                .iter()
                .filter(|attr| attr.path().is_ident("cfg"))
                .filter_map(|attr| attr.parse_args::<syn::MetaNameValue>().ok())
                .map(|feature| feature.value.to_token_stream().to_string())
                .next()
        })
        .collect()
}

#[test]
fn a_block_with_a_client_is_on_the_server_half_and_the_alias_on_the_client_half() {
    let args: MethodArgs<Rpcs> = parse_quote!(client = LedgerClient);
    let [server, client] = [r#""server""#, r#""client""#].map(|it| Some(it.to_owned()));
    let block = [server.clone(), server];
    let instance_and_check = [None, None, None];

    let gated = features(expansion(args, ledger()));

    assert_eq!(gated, [&block[..], &instance_and_check, &[client]].concat());
}

#[test]
fn a_block_without_a_client_needs_no_feature() {
    let gated = features(expansion(MethodArgs::<Rpcs>::default(), ledger()));

    assert_eq!(gated, [None, None]);
}

#[test]
fn a_rejected_block_keeps_its_client() {
    let args: MethodArgs<Rpcs> =
        parse_quote!(client = LedgerClient, factory_slice = LedgerFactories);

    let expanded = expansion(args, ledger());

    assert_eq!(
        types(expanded),
        ["__UpwellLedgerClientInstance", "LedgerClient"]
    );
}

#[test]
fn an_inherent_block_has_no_client() {
    let args: MethodArgs = parse_quote!(client = LedgerClient);
    let item = parse_quote!(
        impl Ledger {}
    );
    let error = methods::expand(args, item, &Paths::upwell()).expect_err("the block is rejected");

    assert_eq!(
        error.to_string(),
        "`client` names the client of a spec impl, and this block implements no spec"
    );
}
