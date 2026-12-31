use super::*;
use crate::{Marker, ResolveError};

#[test]
fn only_marker_functions_are_read() {
    let marker = Marker::new(["Orders", "read"]);
    let output = format!(
        "// WARNING: This output format is intended for human consumers only\n\
         fn orders::read(_1: &Orders) -> u8 {{\n    let mut _0: u8;\n}}\n\n\
         fn orders::{marker}() -> (orders::Page<shop::Order>, [(); 1]) {{\n    let mut _0: u8;\n}}\n"
    );

    let types = MarkerTypes::read(&output, "app").expect("the output is readable");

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
        format!("fn a::{marker}() -> (u8, [(); 0]) {{\nfn a::{marker}() -> (u16, [(); 0]) {{\n");

    assert_eq!(
        MarkerTypes::read(&output, "app"),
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
        format!("fn {marker}() -> (u8, [(); 0]) {{\nfn b::{marker}() -> (u16, [(); 0]) {{\n");
    let types = MarkerTypes::read(&output, "app").expect("readable types");

    assert_eq!(types.get("", &marker), Ok(&TypePath::new("u8")));
    assert_eq!(types.get("b", &marker), Ok(&TypePath::new("u16")));
}
