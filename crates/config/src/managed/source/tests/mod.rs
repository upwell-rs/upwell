//! Tests for source loading, split by which source formats are enabled.

#[cfg(feature = "toml")]
mod toml_formats;
#[cfg(not(any(feature = "toml", feature = "yaml")))]
mod without_formats;
