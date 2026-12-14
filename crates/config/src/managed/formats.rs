//! The source formats a [`ConfigManager`] can read: the [`Format`] trait, the runtime
//! [`FormatId`] tag, and the `Toml`, `Yaml` and [`Dynamic`] implementations, each present
//! only when its cargo feature is enabled ([`Dynamic`] reads whichever are).

#[cfg(doc)]
use crate::ConfigManager;
use crate::ConfigValue;

/// A parser from source text to the normalized config tree.
pub(super) type Parser = fn(&str) -> Result<ConfigValue, crate::TemplateError>;

/// Which source format(s) a [`ConfigManager`] reads. Retained as runtime data so the
/// daemon knows how to re-read on reload even after the `Format` type is erased.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormatId {
    Toml,
    Yaml,
    Dynamic,
}

/// A config source format: the file extensions it owns (and their parsers), in
/// precedence order. The type parameter on [`ConfigManager`] is what makes
/// `ConfigManager<Toml>` only try `.toml` while `ConfigManager<Dynamic>` tries all.
pub trait Format: 'static {
    /// The runtime tag recorded on a manager built with this format.
    const ID: FormatId;

    /// The `(extension, parser)` pairs this format loads, highest precedence last
    /// (so later files override earlier on merge).
    fn parsers() -> Vec<(&'static str, Parser)>;
}

/// Reads only TOML (`application.toml`).
#[cfg(feature = "toml")]
pub struct Toml;

#[cfg(feature = "toml")]
impl Format for Toml {
    const ID: FormatId = FormatId::Toml;

    fn parsers() -> Vec<(&'static str, Parser)> {
        vec![("toml", crate::format::toml::from_str)]
    }
}

/// Reads only YAML (`application.yaml` / `.yml`).
#[cfg(feature = "yaml")]
pub struct Yaml;

#[cfg(feature = "yaml")]
impl Format for Yaml {
    const ID: FormatId = FormatId::Yaml;

    fn parsers() -> Vec<(&'static str, Parser)> {
        vec![
            ("yaml", crate::format::yaml::from_str),
            ("yml", crate::format::yaml::from_str),
        ]
    }
}

/// Reads every enabled format, letting the file extension decide the parser.
pub struct Dynamic;

impl Format for Dynamic {
    const ID: FormatId = FormatId::Dynamic;

    fn parsers() -> Vec<(&'static str, Parser)> {
        Vec::from([
            #[cfg(feature = "toml")]
            ("toml", crate::format::toml::from_str as Parser),
            #[cfg(feature = "yaml")]
            ("yaml", crate::format::yaml::from_str as Parser),
            #[cfg(feature = "yaml")]
            ("yml", crate::format::yaml::from_str as Parser),
        ])
    }
}

/// The `(extension, parser)` pairs for a runtime [`FormatId`] — the reload-time
/// counterpart of [`Format::parsers`], which is only reachable through the erased
/// `Format` type at load.
pub(super) fn parsers_for(format: FormatId) -> Vec<(&'static str, Parser)> {
    match format {
        #[cfg(feature = "toml")]
        FormatId::Toml => Toml::parsers(),
        #[cfg(not(feature = "toml"))]
        FormatId::Toml => vec![],
        #[cfg(feature = "yaml")]
        FormatId::Yaml => Yaml::parsers(),
        #[cfg(not(feature = "yaml"))]
        FormatId::Yaml => vec![],
        FormatId::Dynamic => Dynamic::parsers(),
    }
}

#[cfg(test)]
mod tests;
