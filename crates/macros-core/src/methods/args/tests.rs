use quote::{ToTokens as _, quote};

use super::*;

/// The error of the arguments `args`, which do not parse.
fn error(args: proc_macro2::TokenStream) -> String {
    syn::parse2::<MethodArgs>(args)
        .err()
        .expect("the arguments are rejected")
        .to_string()
}

#[test]
fn the_client_has_a_name_and_an_optional_visibility() {
    let cases = [
        (quote!(client = UserClient), quote!(), "UserClient"),
        (quote!(client = pub UserClient,), quote!(pub), "UserClient"),
        (
            quote!(client = pub(crate) r#Users, upwell = ::upwell),
            quote!(pub(crate)),
            "r#Users",
        ),
        (
            quote!(client = pub(in crate::api) UserClient),
            quote!(pub(in crate::api)),
            "UserClient",
        ),
    ];

    for (args, vis, name) in cases {
        let args: MethodArgs = syn::parse2(args).expect("the arguments parse");
        let client = args.client.expect("there is a client");

        assert_eq!(client.vis.to_token_stream().to_string(), vis.to_string());
        assert_eq!(client.ident.to_string(), name);
    }
}

#[test]
fn a_client_without_a_plain_name_is_rejected() {
    let cases = [
        quote!(client),
        quote!(client UserClient),
        quote!(client =),
        quote!(client = , upwell = ::upwell),
        quote!(client = pub),
        quote!(client = "UserClient"),
        quote!(client = _),
        quote!(client = Self),
        quote!(client = api::UserClient),
        quote!(client = UserClient<C>),
    ];

    for args in cases {
        let shown = args.to_string();

        assert_eq!(
            error(args),
            "expected an optional visibility and the name of the client, such as \
             `client = pub UserClient`",
            "{shown}"
        );
    }
}

#[test]
fn a_second_client_is_rejected() {
    assert_eq!(
        error(quote!(client = UserClient, client = pub OrderClient)),
        "duplicate `client` argument"
    );
}

#[test]
fn an_unknown_argument_names_those_there_are() {
    assert_eq!(
        error(quote!(clients = UserClient)),
        "unknown argument `clients`, expected one of: factory_slice, client, upwell, crate"
    );
}
