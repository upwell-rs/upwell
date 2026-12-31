//! Builds a small workspace with Cargo, and reads the contracts that `finish!` wrote.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use semver::Version;
use tempfile::TempDir;
use upwell_contract::{
    Contract, ErrorBody, ErrorCase, Input, Marker, Operation, Output as OperationOutput, Protocol,
};

const WORKSPACE: &str = r#"
    [workspace]
    members = ["app", "client", "mail", "types"]
    resolver = "3"
    [profile.dev]
    debug = false
"#;
/// The dependency on the macros is added to it.
const APP_MANIFEST: &str = r#"
    [package]
    name = "shop-app"
    version = "0.1.0"
    edition = "2024"
    [features]
    receipts = []
    [dependencies]
    api = { path = "../types", package = "shop-types" }
    mail = { path = "../mail" }
"#;
/// The macro crate of a protocol. Its handler macro generates markers only for the contracts.
const MAIL_MANIFEST: &str = r#"
    [package]
    name = "mail"
    version = "0.1.0"
    edition = "2024"
    [lib]
    proc-macro = true
"#;
const MAIL: &str = r#"
    use proc_macro::TokenStream;
    #[proc_macro]
    pub fn described(input: TokenStream) -> TokenStream {
        if std::env::var_os("UPWELL_CONTRACT").is_some() { input } else { TokenStream::new() }
    }
"#;
const TYPES_MANIFEST: &str = r#"
    [package]
    name = "shop-types"
    version = "0.1.0"
    edition = "2024"
"#;
const CLIENT_MANIFEST: &str = r#"
    [package]
    name = "shop-client"
    version = "0.1.0"
    edition = "2024"
"#;
const TYPES: &str = "
    mod model { pub struct Order; pub struct Receipt; pub struct Problem; }
    pub use model::*;
";
const FOLDER: &str = r#"contract = "../client/contract""#;

/// A protocol that Upwell does not know.
#[derive(Clone, Debug, PartialEq)]
struct Mail;

impl Protocol for Mail {
    type Service = ();
    type Operation = String;
    type Input = ();
    type Output = ();
    type Error = u16;

    const NAME: &'static str = "mail";
    const VERSION: Version = Version::new(0, 3, 0);
}

/// A workspace with an app, its types and a protocol's macro crate.
struct Shop(TempDir);

impl Shop {
    fn new() -> Self {
        let shop = Self(TempDir::new().expect("a temporary directory"));
        let macros = PathBuf::from(variable("CARGO_MANIFEST_DIR"));
        let lock = fs::read_to_string(macros.join("../../Cargo.lock")).expect("the versions");

        shop.write("Cargo.toml", WORKSPACE);
        shop.write("Cargo.lock", &lock);
        shop.write("app/Cargo.toml", &manifest());
        shop.write("app/src/lib.rs", &library("Orders", ""));
        shop.write("client/Cargo.toml", CLIENT_MANIFEST);
        shop.write("client/src/main.rs", "fn main() {}");
        shop.write("mail/Cargo.toml", MAIL_MANIFEST);
        shop.write("mail/src/lib.rs", MAIL);
        shop.write("types/Cargo.toml", TYPES_MANIFEST);
        shop.write("types/src/lib.rs", TYPES);

        shop
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);

        fs::create_dir_all(path.parent().expect("a parent")).expect("a source directory");
        fs::write(path, text).expect("the source is writable");
    }

    fn cargo(&self, arguments: &[&str]) -> Output {
        self.cargo_in("shop-app", arguments)
    }

    fn cargo_in(&self, package: &str, arguments: &[&str]) -> Output {
        Command::new(variable("CARGO"))
            .args(arguments)
            .args(["--package", package])
            .env("CARGO_TARGET_DIR", self.0.path().join("target"))
            .current_dir(self.0.path())
            .output()
            .expect("Cargo runs")
    }

    /// Builds the app and returns what Cargo reported.
    fn build(&self, arguments: &[&str]) -> String {
        let output = self.cargo(&[&["build"], arguments].concat());
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();

        assert!(output.status.success(), "{errors}");

        errors
    }

    /// Builds the client and returns what it prints.
    fn run_client(&self) -> String {
        let output = self.cargo_in("shop-client", &["run"]);

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// The contracts in every directory of the build.
    fn contracts(&self) -> Vec<PathBuf> {
        let mut contracts = Vec::new();

        find_contracts(&self.0.path().join("target"), &mut contracts);
        contracts.sort();

        contracts
    }

    fn contract(&self) -> PathBuf {
        let mut contracts = self.contracts();

        assert_eq!(contracts.len(), 1, "{contracts:?}");

        contracts.remove(0)
    }
}

fn manifest() -> String {
    let macros = PathBuf::from(variable("CARGO_MANIFEST_DIR"));

    format!(
        "{APP_MANIFEST}upwell-macros = {{ path = '{}' }}",
        macros.display()
    )
}

/// Reads what the test runner sets, because CI can run the tests in another place than it built
/// them.
fn variable(name: &str) -> OsString {
    std::env::var_os(name).unwrap_or_else(|| panic!("the test runner sets `{name}`"))
}

fn find_contracts(directory: &Path, contracts: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("a readable directory") {
        let path = entry.expect("a readable entry").path();

        if path.is_dir() {
            find_contracts(&path, contracts);
        } else if path.parent().is_some_and(|parent| parent.ends_with("mail"))
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
        {
            contracts.push(path);
        }
    }
}

/// The source of the app, with one service and the arguments of `finish!`, which comes before the
/// handlers. The functions are what a handler macro would write.
fn library(service: &str, arguments: &str) -> String {
    source(service, arguments, "api")
}

/// The source of a crate whose handlers return a type of the crate `types`.
fn source(service: &str, arguments: &str, types: &str) -> String {
    let marker = |place| Marker::new([service, "read", place]);
    let output = OperationOutput::new(marker("output"), ());
    let mut operation = Operation::new("read", "inbox".to_owned(), output);

    operation.inputs = vec![Input::new("id", marker("id"), ())];
    operation.errors = vec![ErrorCase::new(ErrorBody::Type(marker("body")), 404)];

    let record: Contract<Mail, Marker> = Contract::new(service, (), vec![operation]);
    let record = record.to_json().expect("the record is serializable");

    format!(
        r#"
        #![deny(warnings)]
        upwell_macros::finish!({arguments});
        pub mod orders {{
            #[cfg(not(feature = "receipts"))] pub use {types}::Order as Answer;
            #[cfg(feature = "receipts")] pub use {types}::Receipt as Answer;
            macro_rules! generated {{ () => {{ mail::described! {{
                fn {input}(_: u64) -> [(); 0] {{ loop {{}} }}
                fn {output}(_: Vec<Answer>) -> [();
                    crate::__upwell_contract::Paths::<Vec<Answer>>::LOCAL
                ] {{ loop {{}} }}
                fn {body}(_: api::Problem) -> [(); 0] {{ loop {{}} }}
                fn {function}() -> &'static str {{ {record:?} }}
            }} }} }}
            generated!();
        }}
        "#,
        input = marker("id"),
        output = marker("output"),
        body = marker("body"),
        function = upwell_contract::record_function([service]),
    )
}

fn read(path: &Path) -> Contract<Mail> {
    let json = fs::read_to_string(path).expect("the contract was written");

    Contract::from_json(&json).expect("the contract is valid")
}

fn output(path: &Path) -> String {
    read(path).operations[0].output.ty.to_string()
}

fn compiles_the_app(report: &str) -> bool {
    report.contains("Compiling shop-app")
}

#[test]
fn a_build_writes_the_contracts() {
    let shop = Shop::new();

    shop.build(&[]);

    let path = shop.contract();
    let operation = &read(&path).operations[0];

    assert!(path.ends_with("mail/Orders.json"));
    assert_eq!(operation.inputs[0].ty.as_str(), "u64");
    assert_eq!(
        operation.output.ty.as_str(),
        "::std::vec::Vec<::shop_types::Order>"
    );
    assert!(matches!(
        &operation.errors[0].body,
        ErrorBody::Type(ty) if ty.as_str() == "::shop_types::Problem"
    ));
    assert!(
        !compiles_the_app(&shop.build(&[])),
        "the written files do not cause another build"
    );

    fs::remove_file(&path).expect("the contract is removable");
    shop.build(&[]);

    assert!(path.exists(), "a deleted file is written again");
}

#[test]
fn a_renamed_service_loses_its_old_file() {
    let shop = Shop::new();

    shop.build(&[]);
    shop.write("app/src/lib.rs", &library("Invoices", ""));
    shop.build(&[]);

    assert!(shop.contract().ends_with("mail/Invoices.json"));
}

#[test]
fn a_crate_that_does_not_compile_keeps_its_contracts() {
    let shop = Shop::new();

    shop.build(&[]);
    shop.write(
        "app/src/lib.rs",
        "upwell_macros::finish!(); pub fn broken() -> Missing { loop {} }",
    );

    let failed = shop.cargo(&["build"]);
    let errors = String::from_utf8_lossy(&failed.stderr);

    assert!(errors.contains("cannot find type `Missing`"), "{errors}");
    assert!(
        errors.contains("contracts of this crate were not updated"),
        "{errors}"
    );
    assert!(shop.contract().ends_with("mail/Orders.json"));
}

#[test]
fn each_configuration_has_its_own_contracts() {
    let shop = Shop::new();

    shop.write("app/build.rs", "fn main() {}");
    shop.build(&[]);

    let path = shop.contract();

    shop.build(&["--features", "receipts"]);

    let receipts: Vec<_> = shop
        .contracts()
        .into_iter()
        .filter(|other| *other != path)
        .collect();

    assert_eq!(output(&path), "::std::vec::Vec<::shop_types::Order>");
    assert_eq!(receipts.len(), 1);
    assert_eq!(
        output(&receipts[0]),
        "::std::vec::Vec<::shop_types::Receipt>"
    );
}

#[test]
fn a_client_crate_gets_its_own_copy() {
    let shop = Shop::new();
    let folder = shop.0.path().join("client/contract/mail");

    shop.write("app/src/lib.rs", &library("Orders", FOLDER));
    shop.build(&[]);

    assert_eq!(
        read(&folder.join("Orders.json")),
        read(&shop.contract()),
        "both files are the same"
    );
    shop.build(&[]);

    assert!(
        !compiles_the_app(&shop.build(&[])),
        "the copy causes one more build"
    );

    fs::write(folder.join("Orders.json"), "{}").expect("the copy is writable");
    shop.build(&[]);

    assert_eq!(read(&folder.join("Orders.json")), read(&shop.contract()));

    fs::remove_dir_all(&folder).expect("the copy is removable");
    shop.build(&[]);

    assert!(folder.join("Orders.json").exists());

    shop.write("app/src/lib.rs", &library("Invoices", FOLDER));
    shop.build(&[]);

    assert!(folder.join("Invoices.json").exists());
    assert!(!folder.join("Orders.json").exists());
}

#[test]
fn a_binary_can_use_the_library_of_its_package() {
    let shop = Shop::new();
    let binary = source("Orders", "", "shop_app");

    shop.write("app/src/lib.rs", "pub use api::*;\npub struct Order;");
    shop.write("app/src/main.rs", &format!("{binary}\nfn main() {{}}"));
    shop.write(
        "app/Cargo.toml",
        &format!(
            "{}\n[[bin]]\nname = \"shop_app\"\npath = \"src/main.rs\"",
            manifest()
        ),
    );
    shop.build(&[]);

    assert_eq!(
        output(&shop.contract()),
        "::std::vec::Vec<::shop_app::Order>"
    );
}

#[test]
fn a_client_is_built_again_for_a_new_contract() {
    let shop = Shop::new();

    shop.write("app/src/lib.rs", &library("Orders", FOLDER));
    shop.build(&[]);
    shop.write(
        "client/src/main.rs",
        r#"fn main() { print!("{}", include_str!("../contract/mail/Orders.json")); }"#,
    );

    assert!(shop.run_client().contains("::shop_types::Order"));

    shop.build(&["--features", "receipts"]);

    assert!(shop.run_client().contains("::shop_types::Receipt"));
}

#[test]
fn clippy_writes_the_contracts_too() {
    let shop = Shop::new();
    let output = shop.cargo(&["clippy"]);
    let errors = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "{errors}");
    assert!(!errors.contains("were not updated"), "{errors}");
    assert!(shop.contract().ends_with("mail/Orders.json"));
}
