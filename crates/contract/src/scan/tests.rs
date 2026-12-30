use super::local_paths;

#[test]
fn each_path_of_the_crate_has_its_bit() {
    for (ty, expected) in [
        ("u8", 0),
        ("app::Order", 0b1),
        ("app_types::Order", 0),
        ("shop::app::Order", 0),
        (
            "shop::Page<app::http::Order, http::Order, app::Root>",
            0b1010,
        ),
        ("&'static dyn shop::Each<Item = app::Order>", 0b10),
    ] {
        assert_eq!(local_paths(ty, "app::orders"), expected, "for `{ty}`");
    }
}

#[test]
fn paths_after_the_last_bit_are_left_out() {
    let ty = ["app::A"; 40].join(", ");

    assert_eq!(local_paths(&ty, "app"), 0xffff_ffff);
}
