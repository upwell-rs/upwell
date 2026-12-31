//! Compiles generated records with the real compiler and reads them back.

use proc_macro2::{Span, TokenStream};
use quote::quote;
use semver::Version;
use syn::{Attribute, Ident, ImplItemFn, ItemImpl, ReturnType, Type, parse_quote};
use tempfile::TempDir;
use upwell_contract::{
    CompiledCrate, Contract, ErrorBody, ErrorCase, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV,
    MARKER_COMPILER_ENV_VALUE, MARKER_SUPPORT, Operation, Output, Protocol,
};
use upwell_macros_core::contract::ContractRecord;

/// A protocol whose services have a path.
#[derive(Clone, Debug, PartialEq)]
struct Http;

impl Protocol for Http {
    type Service = String;
    type Operation = ();
    type Input = ();
    type Output = ();
    type Error = ();

    const NAME: &'static str = "http";
    const VERSION: Version = Version::new(1, 0, 0);
}

/// A second protocol that describes the same blocks.
#[derive(Clone, Debug, PartialEq)]
struct Mail;

impl Protocol for Mail {
    type Service = ();
    type Operation = ();
    type Input = ();
    type Output = ();
    type Error = ();

    const NAME: &'static str = "mail";
    const VERSION: Version = Version::new(1, 0, 0);
}

/// Two modules have a block for a type with the same name, and one type has two blocks. The app is
/// compiled without a `cfg` that one method asks for.
fn app() -> String {
    let support: TokenStream = MARKER_SUPPORT.parse().expect("the module is valid Rust");
    let orders = block(
        "Orders",
        &[
            method("read", &parse_quote!(Vec<Self>)),
            method("bulk", &parse_quote!(Missing)),
        ],
    );
    let more_orders = block("Orders", &[method("write", &parse_quote!(Cow<str>))]);
    let admin = block(
        "AdminOrders",
        &[method("read", &parse_quote!(Option<Self>))],
    );
    let watch = block(
        "Watch",
        &[method(
            "read",
            &parse_quote!(impl Iterator<Item = &u8> + '_),
        )],
    );

    quote! {
        #support
        pub mod shop {
            use std::borrow::Cow;
            pub struct Orders;
            impl crate::Failure for Orders { type Body = u16; }
            #orders
            #more_orders
        }
        pub mod admin {
            pub struct Orders;
            impl crate::Failure for Orders { type Body = Orders; }
            #admin
        }
        pub mod watch {
            pub struct Orders;
            impl crate::Failure for Orders { type Body = Orders; }
            #watch
        }
        pub trait Failure { type Body; }
    }
    .to_string()
}

fn method(name: &str, output: &Type) -> ImplItemFn {
    let name = Ident::new(name, Span::call_site());
    let condition: Option<Attribute> = (name == "bulk").then(|| parse_quote!(#[cfg(bulk)]));

    parse_quote!(#condition fn #name(&self) -> #output { loop {} })
}

fn block(name: &str, methods: &[ImplItemFn]) -> TokenStream {
    let error = parse_quote!(<Self as crate::Failure>::Body);

    [
        record(Http, name, "/\"orders\"".to_owned(), methods, &error),
        record(Mail, name, (), methods, &error),
    ]
    .into_iter()
    .collect()
}

/// Describes a block as the macro of the protocol `P` does.
fn record<P>(
    _: P,
    name: &str,
    attributes: P::Service,
    methods: &[ImplItemFn],
    error: &Type,
) -> TokenStream
where
    P: Protocol<Operation = (), Output = (), Error = ()>,
{
    let block: ItemImpl = parse_quote!(impl Orders {});
    let mut record: ContractRecord<'_, P> = ContractRecord::new(&block, name, attributes);

    for method in methods {
        let name = method.sig.ident.to_string();
        let ReturnType::Type(_, output) = &method.sig.output else {
            panic!("the method returns a type");
        };
        let mut described = record.method(&name, method);
        let output = described.marker("output", output);
        let body = described.marker("error", error);
        let mut operation = Operation::new(name, (), Output::new(output, ()));

        operation.errors = vec![ErrorCase::new(ErrorBody::Type(body), ())];
        described
            .operation(operation)
            .expect("the record is serializable");
    }

    record.into_tokens()
}

/// The service, the operation, and the types of its output and error.
fn types(service: &Contract<Http>) -> [&str; 4] {
    let operation = &service.operations[0];
    let ErrorBody::Type(body) = &operation.errors[0].body else {
        panic!("the error has a typed body");
    };

    [
        &service.name,
        &operation.name,
        operation.output.ty.as_str(),
        body.as_str(),
    ]
}

#[test]
fn generated_records_name_the_types_of_their_block() {
    let directory = TempDir::new().expect("a temporary directory");
    let mut services: Vec<Contract<Http>> = Vec::new();
    let mut mail = Vec::new();
    let mut problems = Vec::new();

    upwell_test_utils::compile_library(directory.path(), "app.rs", &app(), |rustc| {
        rustc
            .arg("-oapp.mir")
            .args(MARKER_COMPILER_ARGS)
            .env(MARKER_COMPILER_ENV, MARKER_COMPILER_ENV_VALUE)
    });

    let output = std::fs::read_to_string(directory.path().join("app.mir")).expect("the output");

    for contract in upwell_contract::read_contracts(&output, &CompiledCrate::new("app")) {
        match contract {
            Ok(contract) if contract.protocol() == Mail::NAME => {
                mail.push(contract.name().to_owned());
            }
            Ok(contract) => {
                let json = contract.to_json().expect("serializable");

                services.push(Contract::from_json(&json).expect("the protocol's own types"));
            }
            Err(problem) => problems.push(problem.to_string()),
        }
    }

    services.sort_by(|left, right| types(left).cmp(&types(right)));

    let described: Vec<_> = services.iter().map(types).collect();

    assert_eq!(
        described,
        [
            [
                "AdminOrders",
                "read",
                "::std::option::Option<::app::admin::Orders>",
                "::app::admin::Orders"
            ],
            [
                "Orders",
                "read",
                "::std::vec::Vec<::app::shop::Orders>",
                "u16"
            ],
            ["Orders", "write", "::std::borrow::Cow<'_, str>", "u16"],
        ]
    );
    assert_eq!(
        mail,
        ["Orders", "Orders", "AdminOrders"],
        "both protocols describe a block"
    );
    assert_eq!(services[0].attributes, "/\"orders\"");
    assert_eq!(
        problems,
        ["the service `Watch` has no contract: `impl Iterator<Item = &u8> + '_` has no name \
             that a client could use"; 2]
    );
}
