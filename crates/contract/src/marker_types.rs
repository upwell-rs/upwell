//! Reading the types of marker functions from the compiler's output.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::path::LocalPaths;
use crate::{Marker, ResolveError, TypePath};

/// Compiler arguments that print the marker functions, in addition to the arguments of the build.
///
/// `--emit=mir` prints a type by a public path, following re-exports. The second argument stops the
/// compiler from shortening that to a bare name, and the third lets a marker use
/// [`core::any::type_name`] in its signature. Those two are unstable, so they also need
/// [`MARKER_COMPILER_ENV`] on a stable toolchain. The last argument hides warnings, which the app's
/// normal build shows.
pub const MARKER_COMPILER_ARGS: [&str; 4] = [
    "--emit=mir",
    "-Ztrim-diagnostic-paths=no",
    "-Zcrate-attr=feature(const_type_name)",
    "--cap-lints=allow",
];

/// Environment variable that lets a stable compiler accept [`MARKER_COMPILER_ARGS`].
pub const MARKER_COMPILER_ENV: &str = "RUSTC_BOOTSTRAP";

/// Value of [`MARKER_COMPILER_ENV`].
pub const MARKER_COMPILER_ENV_VALUE: &str = "1";

/// The types of all marker functions in one crate, by the module of the function.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerTypes(BTreeMap<(String, Marker), TypePath>);

impl MarkerTypes {
    /// Reads the output of a build of `crate_name` with [`MARKER_COMPILER_ARGS`].
    pub fn read(output: &str, crate_name: &str) -> Result<Self, ResolveError> {
        let signatures = output.lines().filter_map(Signature::parse);
        let mut types = BTreeMap::new();

        for signature in signatures {
            let ty = TypePath::from_compiler(signature.ty, crate_name, signature.local)?;

            match types.entry((signature.module.to_owned(), signature.marker)) {
                Entry::Vacant(entry) => {
                    entry.insert(ty);
                }
                Entry::Occupied(entry) if *entry.get() != ty => {
                    return Err(ResolveError::AmbiguousMarker {
                        marker: entry.key().1.clone(),
                        first: entry.get().clone(),
                        second: ty,
                    });
                }
                Entry::Occupied(_) => {}
            }
        }

        Ok(Self(types))
    }

    /// The type of one marker function in `module`, such as `orders::admin`.
    pub fn get(&self, module: &str, marker: &Marker) -> Result<&TypePath, ResolveError> {
        self.0
            .get(&(module.to_owned(), marker.clone()))
            .ok_or_else(|| ResolveError::MissingMarker {
                marker: marker.clone(),
            })
    }
}

/// Splits the path of a function into its module and name.
pub(crate) fn split_function(path: &str) -> (&str, &str) {
    path.rsplit_once("::").unwrap_or(("", path))
}

/// A line such as `fn orders::__upwell_type_x() -> (shop::Order, [(); 0]) {`.
struct Signature<'a> {
    module: &'a str,
    marker: Marker,
    ty: &'a str,
    local: LocalPaths,
}

impl<'a> Signature<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (path, output) = line.strip_prefix("fn ")?.split_once("() -> (")?;
        let (ty, local) = output.strip_suffix("]) {")?.rsplit_once(", [(); ")?;
        let (module, name) = split_function(path);
        let local: usize = local.parse().ok()?;

        Some(Self {
            module,
            marker: Marker::from_function(name)?,
            ty,
            local: LocalPaths::new(local),
        })
    }
}

#[cfg(test)]
mod tests;
