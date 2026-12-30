use super::Marker;

#[test]
fn a_marker_is_an_identifier() {
    let marker = Marker::new(["src/orders.rs:12:5", "Orders", "read_one", "output"]);

    assert!(
        marker
            .as_str()
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    );
    assert_eq!(Marker::from_function(marker.as_str()), Some(marker));
}

#[test]
fn different_parts_give_different_markers() {
    let markers = [
        Marker::new(["a", "b"]),
        Marker::new(["ab"]),
        Marker::new(["a_b"]),
        Marker::new(["a__b"]),
        Marker::new(["a.b"]),
        Marker::new(["a", "", "b"]),
        Marker::new(["å"]),
    ];

    for (index, marker) in markers.iter().enumerate() {
        assert!(!markers[index + 1..].contains(marker), "{marker} repeats");
    }
}

#[test]
fn other_functions_are_not_markers() {
    assert_eq!(Marker::from_function("read"), None);
}
