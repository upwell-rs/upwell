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

#[cfg(not(any(feature = "toml", feature = "yaml")))]
mod without_formats {
    use std::fs;

    use crate::managed::{ConfigError, ConfigManager, Dynamic};
    use tempfile::{Builder, TempDir};

    fn temp_config_dir() -> TempDir {
        Builder::new()
            .prefix("upwell-config-no-formats-")
            .tempdir()
            .expect("create isolated config directory")
    }

    fn rejected_path(result: Result<ConfigManager<Dynamic>, ConfigError>) -> std::path::PathBuf {
        match result {
            Err(ConfigError::UnsupportedFormat { path }) => path,
            Err(error) => panic!("unexpected error: {error}"),
            Ok(_) => panic!("an unreadable config file was silently ignored"),
        }
    }

    #[test]
    fn base_file_without_any_format_is_rejected() {
        let directory = temp_config_dir();
        let path = directory.path().join("application.toml");

        fs::write(&path, "value = 1\n").expect("write base config");

        let rejected = rejected_path(ConfigManager::<Dynamic>::load_in_explicit(
            directory.path(),
            &[],
        ));

        assert_eq!(rejected, path);
    }

    #[test]
    fn active_profile_file_without_any_format_is_rejected() {
        let directory = temp_config_dir();
        let path = directory.path().join("application-cli.yaml");

        fs::write(&path, "value: 1\n").expect("write profile config");
        fs::write(directory.path().join("application-other.toml"), "")
            .expect("write inactive profile");

        let rejected = rejected_path(ConfigManager::<Dynamic>::load_in_explicit(
            directory.path(),
            &[String::from("cli")],
        ));

        assert_eq!(rejected, path);
    }

    #[test]
    fn empty_and_missing_directories_load_without_any_format() {
        let directory = temp_config_dir();
        let missing = directory.path().join("missing");

        fs::write(directory.path().join("unrelated.toml"), "").expect("write unrelated file");

        assert!(ConfigManager::<Dynamic>::load_in_explicit(directory.path(), &[]).is_ok());
        assert!(ConfigManager::<Dynamic>::load_in_explicit(&missing, &[]).is_ok());
    }
}
