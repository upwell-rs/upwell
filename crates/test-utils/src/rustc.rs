//! Running the real compiler in tests.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::run_command;

/// Writes `source` to `file` in `directory` and compiles it as a library, with what `configure`
/// adds to the command.
pub fn compile_library(
    directory: &Path,
    file: &str,
    source: &str,
    configure: impl FnOnce(&mut Command) -> &mut Command,
) {
    let compiler: OsString = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut command = Command::new(compiler);

    fs::write(directory.join(file), source).expect("the source is writable");
    command
        .current_dir(directory)
        .args([file, "--edition=2024", "--crate-type=lib"]);

    let output = run_command("rustc", configure(&mut command));

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
