//! File discovery, parsing and merging for [`ConfigManager`](super::ConfigManager) sources.

use std::path::{Path, PathBuf};

use tracing::{debug, trace};

use crate::{ConfigValue, ResolverChain};

use super::merge_into;
use crate::managed::ConfigError;
use crate::managed::formats::Parser;

/// Fails with [`ConfigError::UnsupportedFormat`] when `dir` holds a base or active-profile
/// config file that no enabled format can read. A missing directory is not an error.
pub(super) fn reject_unreadable_sources(dir: &Path, active: &[String]) -> Result<(), ConfigError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(ConfigError::Io {
                path: dir.to_path_buf(),
                source,
            });
        }
    };
    let mut found = Vec::new();

    for entry in entries {
        let path = entry
            .map_err(|source| ConfigError::Io {
                path: dir.to_path_buf(),
                source,
            })?
            .path();
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        let named = stem.is_some_and(|stem| {
            stem == "application"
                || active
                    .iter()
                    .any(|profile| stem.strip_prefix("application-") == Some(profile))
        });

        if named && path.extension().is_some() && path.is_file() {
            found.push(path);
        }
    }

    match found.into_iter().min() {
        Some(path) => Err(ConfigError::UnsupportedFormat { path }),
        None => Ok(()),
    }
}

/// Merges a single source file into `root`, selecting the parser by the file's
/// extension. A source with no matching parser is skipped.
pub(super) fn merge_file(
    root: &mut ConfigValue,
    path: &Path,
    parsers: &[(&'static str, Parser)],
) -> Result<(), ConfigError> {
    let extension = path.extension().and_then(|ext| ext.to_str());

    let Some((_, parse)) = parsers.iter().find(|(ext, _)| Some(*ext) == extension) else {
        trace!(target: "upwell::config", path = %path.display(), "no parser for source extension, skipping");

        return Ok(());
    };

    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parsed = parse(&text).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })?;

    merge_into(root, parsed);

    Ok(())
}

pub(super) fn parser_for(
    path: &Path,
    parsers: &[(&'static str, Parser)],
) -> Result<Parser, ConfigError> {
    let extension = path.extension().and_then(|extension| extension.to_str());

    parsers
        .iter()
        .find(|(candidate, _)| Some(*candidate) == extension)
        .map(|(_, parser)| *parser)
        .ok_or_else(|| ConfigError::UnsupportedFormat {
            path: path.to_path_buf(),
        })
}

pub(super) fn merge_required_file(
    root: &mut ConfigValue,
    path: &Path,
    parser: Parser,
) -> Result<(), ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let parsed = parser(&text).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })?;

    merge_into(root, parsed);

    Ok(())
}

/// Combines `UPWELL_PROFILES` (consulted first) with the explicitly supplied
/// profiles, preserving order.
pub(super) fn resolve_profiles(explicit: &[String], resolvers: &ResolverChain) -> Vec<String> {
    let mut profiles = Vec::new();

    if let Some(value) = resolvers.resolve("UPWELL_PROFILES") {
        let from_resolvers = value
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        profiles.extend(from_resolvers);
    }

    profiles.extend(explicit.iter().cloned());

    profiles
}

/// Merges every present `stem.<ext>` file under `dir` into `root`, in parser order.
pub(super) fn merge_stem(
    root: &mut ConfigValue,
    dir: &Path,
    stem: &str,
    parsers: &[(&'static str, Parser)],
    sources: &mut Vec<PathBuf>,
) -> Result<(), ConfigError> {
    for (ext, parse) in parsers {
        let path = dir.join(format!("{stem}.{ext}"));

        if !path.exists() {
            trace!(target: "upwell::config", path = %path.display(), "config file absent, skipping");

            continue;
        }

        let text = std::fs::read_to_string(&path).map_err(|source| ConfigError::Io {
            path: path.clone(),
            source,
        })?;
        let parsed = parse(&text).map_err(|source| ConfigError::Parse {
            path: path.clone(),
            source,
        })?;

        merge_into(root, parsed);
        sources.push(path.clone());

        debug!(target: "upwell::config", path = %path.display(), "merged config file");
    }

    Ok(())
}
