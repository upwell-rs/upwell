//! Compiles generated records with the real compiler and reads them back.

use std::path::Path;
use std::process::Command;

use proc_macro2::{Span, TokenStream};
use quote::quote;
use semver::Version;
use syn::{Attribute, Ident, ImplItemFn, ReturnType, Type, parse_quote};
use tempfile::TempDir;
use upwell_contract::{
    Contract, ErrorBody, ErrorCase, MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, MARKER_SUPPORT,
    Operation, Output, Protocol, read_contracts,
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
        &[method("read", &parse_quote!(impl Iterator<Item = u8>))],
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
    let self_ty = parse_quote!(Orders);
    let path = "/\"orders\"".to_owned();
    let mut record = ContractRecord::<Http>::new(&self_ty, name, path);

    for method in methods {
        let name = method.sig.ident.to_string();
        let ReturnType::Type(_, output) = &method.sig.output else {
            panic!("the method returns a type");
        };
        let mut described = record.method(&name, &method.attrs);
        let output = described.marker("output", output);
        let body = described.marker("error", &parse_quote!(<Self as crate::Failure>::Body));
        let mut operation = Operation::new(name, (), Output::new(output, ()));

        operation.errors = vec![ErrorCase::new(ErrorBody::Type(body), ())];
        described
            .operation(operation)
            .expect("the record is serializable");
    }

    record.into_tokens()
}

/// Compiles the app as the second run of `finish!` does.
fn rustc(directory: &Path, source: &str) {
    let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let (variable, value) = MARKER_COMPILER_ENV;

    std::fs::write(directory.join("app.rs"), source).expect("the source is writable");

    let output = Command::new(compiler)
        .current_dir(directory)
        .env(variable, value)
        .args(["app.rs", "--edition=2024", "--crate-type=lib", "-oapp.mir"])
        .args(MARKER_COMPILER_ARGS)
        .output()
        .expect("the compiler runs");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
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
    let mut problems = Vec::new();

    rustc(directory.path(), &app());

    let output = std::fs::read_to_string(directory.path().join("app.mir")).expect("the output");

    for contract in read_contracts(&output, "app") {
        match contract {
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
    assert_eq!(services[0].attributes, "/\"orders\"");
    assert_eq!(
        problems,
        [
            "the service `Watch` has no contract: `impl Iterator<Item = u8>` has no name \
             that a client could use"
        ]
    );
}
