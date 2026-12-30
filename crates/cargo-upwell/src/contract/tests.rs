use super::*;

#[test]
fn the_output_is_beside_the_metadata() {
    assert_eq!(
        output_path(Path::new("deps/libshop-1a2b.rmeta")),
        Some(PathBuf::from("deps/shop-1a2b.mir"))
    );
    assert_eq!(output_path(Path::new("deps/libshop_macros-1a2b.so")), None);
}
