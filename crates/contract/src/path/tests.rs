use super::*;
use crate::ResolveError;

fn absolute(ty: &str) -> Result<String, ResolveError> {
    TypePath::from_compiler(ty, &CompiledCrate::new("app"), LocalPaths::new(0))
        .map(|path| path.to_string())
}

#[test]
fn every_path_becomes_absolute() {
    for (printed, expected) in [
        ("u64", "u64"),
        ("()", "()"),
        ("shop::Order", "::shop::Order"),
        (
            "std::collections::BTreeMap<std::string::String, std::vec::Vec<shop::Order>>",
            "::std::collections::BTreeMap<::std::string::String, ::std::vec::Vec<::shop::Order>>",
        ),
        ("(shop::A, [shop::B; 32])", "(::shop::A, [::shop::B; 32])"),
        ("&'static mut [u8]", "&'static mut [u8]"),
        (
            "std::boxed::Box<dyn std::iter::Iterator<Item = shop::A> + 'static>",
            "::std::boxed::Box<dyn ::std::iter::Iterator<Item = ::shop::A> + 'static>",
        ),
        ("fn(shop::A) -> u8", "fn(::shop::A) -> u8"),
        ("shop::Flag<true, 3>", "::shop::Flag<true, 3>"),
        ("shop::r#type::A", "::shop::r#type::A"),
        ("(str::A, str)", "(::str::A, str)"),
        (
            "extern \"C-unwind\" fn(shop::A)",
            "extern \"C-unwind\" fn(::shop::A)",
        ),
        (
            "(shop::Flag<'{'>, shop::Flag<'@'>, &'a shop::A)",
            "(::shop::Flag<'{'>, ::shop::Flag<'@'>, &'a ::shop::A)",
        ),
        (
            r"(shop::Flag<'\''>, shop::Flag<'\u{301}'>, shop::Flag<'é'>)",
            r"(::shop::Flag<'\''>, ::shop::Flag<'\u{301}'>, ::shop::Flag<'é'>)",
        ),
    ] {
        assert_eq!(absolute(printed).as_deref(), Ok(expected));
    }
}

#[test]
fn a_path_of_the_compiled_crate_gets_the_crate_name() {
    let path = TypePath::from_compiler(
        "http::Page<http::Order, Root>",
        &CompiledCrate::new("app"),
        LocalPaths::new(0b101),
    );

    assert_eq!(
        path.expect("nameable").as_str(),
        "::app::http::Page<::http::Order, ::app::Root>"
    );
}

#[test]
fn a_type_with_too_many_paths_is_an_error() {
    let ty = |count: usize| format!("({})", vec!["shop::A"; count].join(", "));

    assert!(absolute(&ty(32)).is_ok());
    assert_eq!(
        absolute(&ty(33)),
        Err(ResolveError::TooManyPaths { ty: ty(33) })
    );
}

#[test]
fn a_type_without_a_name_is_an_error() {
    for ty in ["impl std::fmt::Debug", "{closure@src/lib.rs:1:1: 1:3}"] {
        assert_eq!(
            absolute(ty),
            Err(ResolveError::Unnameable { ty: ty.to_owned() })
        );
    }
}

#[test]
fn a_binary_can_use_the_library_of_its_package() {
    let printed = "(app::Order, Own, app)";
    let absolute = |compiled: &CompiledCrate| {
        TypePath::from_compiler(printed, compiled, LocalPaths::new(0b111))
            .map(|path| path.to_string())
    };
    let library = CompiledCrate::new("app");

    assert_eq!(
        absolute(&library).as_deref(),
        Ok("(::app::app::Order, ::app::Own, ::app::app)")
    );
    assert_eq!(
        absolute(&library.with_namesake()).as_deref(),
        Ok("(::app::Order, ::app::Own, ::app::app)")
    );
}
