//! Reading the types of marker functions from the compiler's output.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::{Marker, ResolveError, TypePath};

/// Environment variable that is set while the app is built for its contract.
pub const CONTRACT_ENV: &str = "UPWELL_CONTRACT";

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

/// Environment variable and value that let a stable compiler accept [`MARKER_COMPILER_ARGS`].
pub const MARKER_COMPILER_ENV: (&str, &str) = ("RUSTC_BOOTSTRAP", "1");

/// The types of all marker functions in one crate.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarkerTypes(BTreeMap<Marker, TypePath>);

impl MarkerTypes {
    /// Reads the output of a build of `crate_name` with [`MARKER_COMPILER_ARGS`].
    pub fn read(output: &str, crate_name: &str) -> Result<Self, ResolveError> {
        let mut types = BTreeMap::new();

        for signature in output.lines().filter_map(Signature::parse) {
            let ty = TypePath::from_compiler(signature.ty, crate_name, signature.local)?;

            match types.entry(signature.marker) {
                Entry::Vacant(entry) => {
                    entry.insert(ty);
                }
                Entry::Occupied(entry) if *entry.get() != ty => {
                    return Err(ResolveError::AmbiguousMarker {
                        marker: entry.key().clone(),
                        first: entry.get().to_string(),
                        second: ty.to_string(),
                    });
                }
                Entry::Occupied(_) => {}
            }
        }

        Ok(Self(types))
    }

    /// The type of one marker function.
    pub fn get(&self, marker: &Marker) -> Result<&TypePath, ResolveError> {
        self.0
            .get(marker)
            .ok_or_else(|| ResolveError::MissingMarker {
                marker: marker.clone(),
            })
    }
}

/// A line such as `fn orders::__upwell_type_x() -> (shop::Order, [(); 0]) {`.
struct Signature<'a> {
    marker: Marker,
    ty: &'a str,
    local: usize,
}

impl<'a> Signature<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (path, output) = line.strip_prefix("fn ")?.split_once("() -> (")?;
        let (ty, local) = output.strip_suffix("]) {")?.rsplit_once(", [(); ")?;

        Some(Self {
            marker: Marker::from_function(path.rsplit("::").next()?)?,
            ty,
            local: local.parse().ok()?,
        })
    }
}

#[cfg(test)]
mod tests;
