#[cfg(feature = "toml")]
mod toml_formats;

#[cfg(not(any(feature = "toml", feature = "yaml")))]
#[test]
fn dynamic_without_any_format_rejects_in_memory_documents() {
    let error = match super::ConfigManager::<super::Dynamic>::from_str("") {
        Ok(_) => panic!("a build without formats cannot parse a document"),
        Err(error) => error,
    };

    assert!(matches!(
        error,
        crate::managed::ConfigError::UnsupportedFormat { .. }
    ));
}
