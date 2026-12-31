//! Finds the paths in a type that the compiler printed.

mod local_paths;

pub use local_paths::local_paths;
pub(crate) use local_paths::{MAX_PATHS, literal_end, next_path};

#[cfg(test)]
mod tests;
