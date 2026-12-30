use super::*;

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
    assert!(!call.is_external());
}

#[test]
fn only_builds_of_a_crate_are_described() {
    let build = ["--crate-name=shop", "--out-dir=deps", "--cap-lints=warn"];

    assert!(call(&build).is_some_and(|call| call.is_external()));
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
    let directory = tempfile::TempDir::new().expect("a temporary directory");
    let path = directory.path().join("arguments");
    let argument = format!("@{}", path.display());

    fs::write(&path, "--crate-name\nmy shop\n").expect("the file is writable");

    assert_eq!(
        expand_files(vec!["rustc".to_owned(), argument.clone()]),
        Some(vec![
            "rustc".to_owned(),
            "--crate-name".to_owned(),
            "my shop".to_owned(),
        ])
    );

    fs::remove_file(&path).expect("the file is removable");

    assert_eq!(expand_files(vec![argument]), None);
}
