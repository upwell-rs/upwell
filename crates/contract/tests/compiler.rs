//! Asks the real compiler for the paths of types that are hard to find in source.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;
use upwell_contract::{
    MARKER_COMPILER_ARGS, MARKER_COMPILER_ENV, Marker, MarkerTypes, Operation, Output, Service,
};

/// Types in private modules, with public re-exports, in a crate named `http`.
const TYPES: &str = "
    mod model { pub struct Order; pub struct Page<T>(pub T); pub struct Inner; }
    pub use model::{Order, Page, Inner as Receipt};
    pub type OrderId = u64;
";

/// The app has its own module `http`, and reaches the types through renamed, glob and re-exported
/// imports, `cfg` and macros.
const APP: &str = "
    mod scan { SCAN }
    mod http { pub struct Local; }
    mod shared { pub use ::http::Order as Bought; pub type Many<T> = Vec<Option<T>>; }
    mod orders {
        use crate::shared::*;
        #[cfg(any())] use std::fmt::Debug as Receipt;
        #[cfg(not(any()))] use ::http::Receipt;
        use ::http::{OrderId, Page};
        pub struct Hidden;
        pub trait Failure { type Body; }
        impl Failure for Hidden { type Body = ::http::Order; }
        macro_rules! marker { ($name:ident, $ty:ty) => {
            fn $name() -> ($ty, [(); crate::scan::local_paths(
                ::core::any::type_name::<$ty>(), ::core::module_path!(),
            )]) { loop {} }
        } }
        MARKERS
    }
";

/// Each type as a handler would write it, and the path a client needs.
const CASES: &[(&str, &str)] = &[
    ("Bought", "::http::Order"),
    ("Page<Receipt>", "::http::Page<::http::Receipt>"),
    (
        "Many<Bought>",
        "::std::vec::Vec<::std::option::Option<::http::Order>>",
    ),
    ("OrderId", "u64"),
    ("<Hidden as Failure>::Body", "::http::Order"),
    (
        "std::collections::BTreeMap<String, u8>",
        "::std::collections::BTreeMap<::std::string::String, u8>",
    ),
    ("Hidden", "::app::orders::Hidden"),
    (
        "Page<(crate::http::Local, Receipt)>",
        "::http::Page<(::app::http::Local, ::http::Receipt)>",
    ),
];

fn rustc(directory: &Path, file: &str, source: &str, args: &[&str]) {
    std::fs::write(directory.join(file), source).expect("the source is writable");

    let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let (variable, value) = MARKER_COMPILER_ENV;
    let output = Command::new(compiler)
        .current_dir(directory)
        .env(variable, value)
        .args([file, "--edition=2024", "--crate-type=lib", "-Awarnings"])
        .args(args)
        .output()
        .expect("the compiler runs");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The part of the crate that generated code calls. Its `//!` header cannot stand inside a module.
fn scan_module() -> String {
    include_str!("../src/scan.rs").replace("//!", "//")
}

#[test]
fn the_compiler_names_types_by_their_public_path() {
    let directory = TempDir::new().expect("a temporary directory");
    let marker = |index: usize| Marker::new(["app.rs", &index.to_string()]);
    let markers: String = CASES
        .iter()
        .enumerate()
        .map(|(index, (ty, _))| format!("marker!({}, {ty});\n", marker(index)))
        .collect();

    rustc(directory.path(), "http.rs", TYPES, &[]);

    let mut args = vec!["--extern", "http=libhttp.rlib", "-oapp.mir"];
    args.extend(MARKER_COMPILER_ARGS);
    rustc(
        directory.path(),
        "app.rs",
        &APP.replace("SCAN", &scan_module())
            .replace("MARKERS", &markers),
        &args,
    );

    let output = std::fs::read_to_string(directory.path().join("app.mir")).expect("the output");
    let types = MarkerTypes::read(&output, "app").expect("readable types");
    let service = Service {
        protocol: "http".to_owned(),
        name: "Orders".to_owned(),
        attributes: Default::default(),
        operations: (0..CASES.len())
            .map(|index| Operation {
                name: index.to_string(),
                attributes: Default::default(),
                inputs: Vec::new(),
                output: Output {
                    ty: marker(index),
                    stream: false,
                },
                errors: Vec::new(),
            })
            .collect(),
    }
    .resolve("orders", &types)
    .expect("every marker was compiled");

    for (operation, (written, expected)) in service.operations.iter().zip(CASES) {
        assert_eq!(operation.output.ty.as_str(), *expected, "for `{written}`");
    }
}
