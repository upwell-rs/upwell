use super::*;
use crate::{Marker, ResolveError};

#[test]
fn only_marker_functions_are_read() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "// WARNING: This output format is intended for human consumers only\n\
         fn orders::read(_1: &Orders) -> u8 {{\n    let mut _0: u8;\n}}\n\n\
         fn orders::{marker}(_1: orders::Page<shop::Order>) -> [(); 1] {{\n    let mut _0: u8;\n}}\n"
    );

    let types = MarkerTypes::read(&output, &CompiledCrate::new("app"));

    assert_eq!(
        types.get("orders", &marker).map(|ty| ty.as_str()),
        Ok("::app::orders::Page<::shop::Order>")
    );
}

#[test]
fn a_marker_that_was_not_compiled_is_an_error() {
    let marker = Marker::new(["Orders", "gone"]);

    assert_eq!(
        MarkerTypes::default().get("", &marker),
        Err(ResolveError::MissingMarker { marker })
    );
}

#[test]
fn a_marker_with_two_types_is_an_error() {
    let marker = Marker::new(["Orders", "read"]);
    let output =
        format!("fn a::{marker}(_1: u8) -> [(); 0] {{\nfn a::{marker}(_1: u16) -> [(); 0] {{\n");

    assert_eq!(
        MarkerTypes::read(&output, &CompiledCrate::new("app")).get("a", &marker),
        Err(ResolveError::AmbiguousMarker {
            marker,
            first: TypePath::new("u8"),
            second: TypePath::new("u16"),
        })
    );
}

#[test]
fn modules_have_their_own_markers() {
    let marker = Marker::new(["Orders", "read"]);
    let output =
        format!("fn {marker}(_1: u8) -> [(); 0] {{\nfn b::{marker}(_1: u16) -> [(); 0] {{\n");
    let types = MarkerTypes::read(&output, &CompiledCrate::new("app"));

    assert_eq!(types.get("", &marker), Ok(&TypePath::new("u8")));
    assert_eq!(types.get("b", &marker), Ok(&TypePath::new("u16")));
}

#[test]
fn a_repeated_marker_without_a_type_is_an_error() {
    let marker = Marker::new(["Orders", "read"]);
    let output =
        format!("fn {marker}(_1: u8) -> [(); 0] {{\nfn {marker}(_1: impl Sized) -> [(); 0] {{\n");

    assert!(matches!(
        MarkerTypes::read(&output, &CompiledCrate::new("app")).get("", &marker),
        Err(ResolveError::Unnameable { .. })
    ));
}

#[test]
fn the_support_module_has_its_name() {
    assert!(MARKER_SUPPORT.contains(&format!("mod {MARKER_SUPPORT_MODULE} {{")));
}

#[test]
fn a_marker_can_say_that_its_type_has_no_name() {
    let marker = Marker::unnameable("impl Fn(extern \"C\" fn())");

    assert_eq!(
        MarkerTypes::default().get("", &marker),
        Err(ResolveError::Unnameable {
            ty: "impl Fn(extern 'C' fn())".to_owned()
        })
    );
}
