//! Reading the types of marker functions from the compiler's output.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::{Marker, ResolveError, TypePath};

/// Environment variable that is set while the compiler runs for the contracts of a crate.
pub const CONTRACT_ENV: &str = "UPWELL_CONTRACT";

/// Compiler arguments that print the marker functions, in addition to the arguments of the build.
///
/// `--emit=mir` prints a type by a public path, following re-exports. The second argument stops the
/// compiler from shortening that to a bare name, and the third lets
/// [`MARKER_SUPPORT`] use [`core::any::type_name`]. Those two are unstable, so they also need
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

/// Source of the module that marker functions use, for the root of the crate they are in.
///
/// `crate::__upwell_contract::Paths::<T>::LOCAL` tells which paths in the type `T` are the crate's
/// own. The compiler computes it once for each type, which matters in a crate with many handlers.
pub const MARKER_SUPPORT: &str = concat!(
    "#[doc(hidden)] pub(crate) mod __upwell_contract {\n",
    include_str!("scan.rs"),
    "pub(crate) struct Paths<T: ?Sized>(::core::marker::PhantomData<T>);
    impl<T: ?Sized> Paths<T> {
        pub(crate) const LOCAL: usize =
            local_paths(::core::any::type_name::<T>(), ::core::module_path!());
    } }"
);

/// The types of all marker functions in one crate, by the module of the function.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarkerTypes(BTreeMap<(String, Marker), Result<TypePath, ResolveError>>);

impl MarkerTypes {
    /// Reads the output of a build of `crate_name` with [`MARKER_COMPILER_ARGS`].
    #[must_use]
    pub fn read(output: &str, crate_name: &str) -> Self {
        let signatures = output.lines().filter_map(Signature::parse);
        let mut types = BTreeMap::new();

        for signature in signatures {
            let ty = TypePath::from_compiler(signature.ty, crate_name, signature.local);

            match types.entry((signature.module.to_owned(), signature.marker)) {
                Entry::Vacant(entry) => {
                    entry.insert(ty);
                }
                Entry::Occupied(entry) => {
                    if let (Ok(first), Ok(second)) = (entry.get(), &ty)
                        && first != second
                    {
                        let ambiguous = ResolveError::AmbiguousMarker {
                            marker: entry.key().1.clone(),
                            first: first.to_string(),
                            second: second.to_string(),
                        };

                        *entry.into_mut() = Err(ambiguous);
                    }
                }
            }
        }

        Self(types)
    }

    /// The type of one marker function in `module`, such as `orders::admin`.
    pub fn get(&self, module: &str, marker: &Marker) -> Result<&TypePath, ResolveError> {
        match self.0.get(&(module.to_owned(), marker.clone())) {
            Some(ty) => ty.as_ref().map_err(Clone::clone),
            None => Err(ResolveError::MissingMarker {
                marker: marker.clone(),
            }),
        }
    }
}

/// Splits the path of a function into its module and name.
pub(crate) fn split_function(path: &str) -> (&str, &str) {
    path.rsplit_once("::").unwrap_or(("", path))
}

/// A line such as `fn orders::__upwell_type_x(_1: shop::Order) -> [(); 0] {`.
struct Signature<'a> {
    module: &'a str,
    marker: Marker,
    ty: &'a str,
    local: usize,
}

impl<'a> Signature<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (path, rest) = line.strip_prefix("fn ")?.split_once("(_1: ")?;
        let (ty, local) = rest.strip_suffix("] {")?.rsplit_once(") -> [(); ")?;
        let (module, name) = split_function(path);

        Some(Self {
            module,
            marker: Marker::from_function(name)?,
            ty,
            local: local.parse().ok()?,
        })
    }
}

#[cfg(test)]
mod tests;
