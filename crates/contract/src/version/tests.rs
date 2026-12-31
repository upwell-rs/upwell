use super::*;

#[test]
fn a_breaking_change_is_not_compatible() {
    for (current, other, is_compatible) in [
        (Version::new(0, 1, 2), Version::new(0, 1, 0), true),
        (Version::new(0, 1, 2), Version::new(0, 1, 9), true),
        (Version::new(0, 1, 2), Version::new(0, 2, 0), false),
        (Version::new(0, 1, 2), Version::new(1, 0, 0), false),
        (Version::new(2, 1, 0), Version::new(2, 0, 0), true),
        (Version::new(2, 1, 0), Version::new(2, 7, 0), true),
        (Version::new(2, 1, 0), Version::new(3, 0, 0), false),
    ] {
        assert_eq!(
            compatible(&current).matches(&other),
            is_compatible,
            "{current} and {other}"
        );
    }
}
