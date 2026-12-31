//! Keeping a build cache from skipping the crate.

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime};

use crate::WriteError;

const PREFIX: &str = "upwell-uncached-build-";

/// How long a build cache can need a file. Older ones are deleted.
const LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

/// Writes a file that is never the same, so that a build cache finds no earlier build of a crate
/// that includes it.
///
/// The cache reads the file after the macro has finished, so a later call deletes it.
pub(crate) fn changing_file() -> Result<PathBuf, WriteError> {
    let directory = env::temp_dir();

    delete_old_files(&directory);

    write_new_file(&directory).map_err(|source| WriteError::file(&directory, source))
}

/// Never opens a file that exists, because other users can write to the directory.
fn write_new_file(directory: &Path) -> io::Result<PathBuf> {
    use std::io::Write;

    let since_epoch = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let name = format!("{}-{}", process::id(), since_epoch.as_nanos());
    let path = directory.join(format!("{PREFIX}{name}"));

    File::create_new(&path)?.write_all(name.as_bytes())?;

    Ok(path)
}

/// Failures are ignored, because a file can belong to another user or be deleted by another build.
fn delete_old_files(directory: &Path) {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();

    for entry in entries {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);

        if is_ours && is_old(&entry.path()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn is_old(path: &Path) -> bool {
    let age = fs::symlink_metadata(path)
        .and_then(|metadata| metadata.modified())
        .map(|modified| modified.elapsed().unwrap_or_default());

    age.is_ok_and(|age| age > LIFETIME)
}

#[cfg(test)]
mod tests;
