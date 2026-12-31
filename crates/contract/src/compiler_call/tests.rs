use super::*;

use tempfile::TempDir;

fn task(arguments: &[&str]) -> CompilerTask {
    CompilerTask::new(arguments.iter().map(ToString::to_string).collect())
}

fn call(arguments: &[&str]) -> Option<CompilerCall> {
    match task(arguments) {
        CompilerTask::Build(call) => Some(call),
        CompilerTask::ListFiles | CompilerTask::Other => None,
    }
}

#[test]
fn the_second_run_writes_only_markers() {
    let call = call(&[
        "--crate-name",
        "shop",
        "--edition=2024",
        "src/lib.rs",
        "--error-format=json",
        "--json=diagnostic-rendered-ansi",
        "--emit=dep-info,link",
        "-C",
        "opt-level=3",
        "-Cextra-filename=-1a2b",
        "--cfg",
        "feature=\"bulk\"",
        "--out-dir",
        "deps",
        "-C",
        "incremental=target/incremental",
    ])
    .expect("a build of a crate");
    let mut expected = vec![
        "--crate-name",
        "shop",
        "--edition=2024",
        "src/lib.rs",
        "-C",
        "opt-level=3",
        "-C",
        "extra-filename=-1a2b",
        "--cfg",
        "feature=\"bulk\"",
    ];
    let incremental = format!(
        "-Cincremental={}",
        Path::new("work").join("incremental").display()
    );

    expected.extend([incremental.as_str(), "--out-dir=work"]);
    expected.extend(MARKER_COMPILER_ARGS);

    assert_eq!(call.marker_arguments(Path::new("work")), expected);
    assert_eq!(call.unit_name(), "shop-1a2b");
}

#[test]
fn only_builds_of_a_crate_are_described() {
    let build = ["--crate-name=shop", "--out-dir=deps", "--cap-lints=warn"];

    assert!(call(&build).is_some());
    assert_eq!(call(&[&build[..], &["--test"]].concat()), None);
    assert_eq!(call(&["--crate-name=shop"]), None);
    assert_eq!(call(&["--out-dir=deps"]), None);
    assert_eq!(
        task(&["--crate-name", "shop", "--emit", "dep-info", "-o", "deps.d"]),
        CompilerTask::ListFiles
    );
}

#[test]
fn a_long_command_line_is_read_from_its_file() {
    let directory = TempDir::new().expect("a temporary directory");
    let path = directory.path().join("arguments");
    let argument = format!("@{}", path.display());

    fs::write(&path, "--crate-name\nmy shop\n").expect("the file is writable");

    assert_eq!(
        expand_files(vec!["rustc".to_owned(), argument.clone()]).expect("a readable file"),
        ["rustc", "--crate-name", "my shop"]
    );

    fs::remove_file(&path).expect("the file is removable");

    assert!(matches!(
        expand_files(vec![argument]),
        Err(WriteError::File { .. })
    ));
}

#[test]
fn only_a_crate_of_another_project_is_external() {
    let is_external = |limit: &[&str], package: &str| {
        let build = ["--crate-name=shop", "--out-dir=deps"];

        call(&[&build, limit].concat())
            .expect("a build of a crate")
            .is_external(Path::new(package))
    };

    assert!(!is_external(&[], "/home/me/shop"));
    assert!(is_external(
        &["--cap-lints=allow"],
        "/home/me/shop/vendor/api"
    ));
    assert!(
        !is_external(&["--cap-lints", "warn"], "/home/me/shop"),
        "a project can limit its own lints"
    );
    assert!(is_external(
        &["--cap-lints", "warn"],
        "/home/me/.cargo/registry/src/index/api-1.0.0"
    ));
    assert!(is_external(
        &["--cap-lints", "warn"],
        "/home/me/.cargo/git/checkouts/api-1a2b/3c4d"
    ));
}

#[test]
fn a_binary_knows_the_library_of_its_package() {
    let compiled = |dependency: &str| {
        call(&[
            "--crate-name=shop",
            "--out-dir=deps",
            "--extern",
            "api=deps/libapi.rlib",
            "--extern",
            dependency,
        ])
        .expect("a build of a crate")
        .compiled_crate()
    };
    let shop = CompiledCrate::new("shop");

    assert_eq!(compiled("shop_types=deps/libshop_types.rlib"), shop);
    assert_eq!(
        compiled("priv:shop=deps/libshop.rlib"),
        shop.with_namesake()
    );
}

#[test]
fn contracts_have_an_absolute_directory() {
    let call = call(&["--crate-name=shop", "--out-dir=deps"]).expect("a build of a crate");
    let directory = call.contract_directory().expect("a directory");

    assert!(directory.is_absolute(), "{}", directory.display());
}

#[test]
fn clippy_is_run_without_the_name_of_the_compiler() {
    let own = |arguments: &[&str]| {
        let arguments = arguments.iter().map(OsString::from);

        let own: Vec<_> = own_arguments(arguments).collect();

        own
    };

    assert_eq!(
        own(&["clippy-driver", "/toolchain/bin/rustc", "--crate-name"]),
        ["--crate-name"]
    );
    assert_eq!(
        own(&["/toolchain/bin/rustc", "--crate-name"]),
        ["--crate-name"]
    );
}
