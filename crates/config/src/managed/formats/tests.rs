//! Tests for the runtime format tags when the `toml` feature is disabled.

#[cfg(not(feature = "toml"))]
use super::{FormatId, parsers_for};

#[cfg(not(feature = "toml"))]
#[test]
fn toml_has_no_parsers_without_the_toml_feature() {
    assert!(parsers_for(FormatId::Toml).is_empty());
}

#[cfg(all(feature = "yaml", not(feature = "toml")))]
#[test]
fn yaml_loads_while_toml_has_no_parsers_without_the_toml_feature() {
    let directory = tempfile::Builder::new()
        .prefix("upwell-config-yaml-only-")
        .tempdir()
        .expect("create isolated config directory");

    std::fs::write(directory.path().join("application.yaml"), "value: 7\n")
        .expect("write yaml config");

    let manager = crate::managed::ConfigManager::<crate::managed::Dynamic>::load_in_explicit(
        directory.path(),
        &[],
    )
    .expect("load yaml config");

    assert_eq!(manager.get::<i64>("value").expect("read value"), 7);
    assert!(parsers_for(FormatId::Toml).is_empty());
    assert_eq!(parsers_for(FormatId::Yaml).len(), 2);
}
