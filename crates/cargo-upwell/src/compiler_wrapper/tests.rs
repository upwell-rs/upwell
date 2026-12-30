use super::*;

fn compiles(arguments: &str) -> bool {
    let arguments: Vec<_> = arguments.split(' ').map(OsString::from).collect();

    compiles_app_crate(&arguments)
}

#[test]
fn only_libraries_and_binaries_print_a_contract() {
    assert!(compiles("--crate-name shop src/lib.rs --crate-type lib"));
    assert!(compiles("--crate-name shop src/main.rs --crate-type bin"));

    assert!(!compiles("-vV"));
    assert!(!compiles(
        "- --crate-name ___ --print=file-names --crate-type bin"
    ));
    assert!(!compiles(
        "--crate-name build_script_build build.rs --crate-type bin"
    ));
    assert!(!compiles(
        "--crate-name shop_macros src/lib.rs --crate-type proc-macro"
    ));
}
