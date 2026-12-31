//! Reading the types of marker functions from the compiler's output.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::path::LocalPaths;
use crate::{CompiledCrate, Marker, ResolveError, TypePath};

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

/// Environment variable that lets a stable compiler accept [`MARKER_COMPILER_ARGS`].
pub const MARKER_COMPILER_ENV: &str = "RUSTC_BOOTSTRAP";

/// Value of [`MARKER_COMPILER_ENV`].
pub const MARKER_COMPILER_ENV_VALUE: &str = "1";

/// Name of the module in [`MARKER_SUPPORT`].
pub const MARKER_SUPPORT_MODULE: &str = "__upwell_contract";

/// Source of the module that marker functions use, for the root of the crate they are in.
///
/// `crate::__upwell_contract::Paths::<T>::LOCAL` tells which paths in the type `T` are the crate's
/// own. The compiler computes it once for each type, which matters in a crate with many handlers.
pub const MARKER_SUPPORT: &str = concat!(
    "#[doc(hidden)] pub(crate) mod __upwell_contract {\n",
    include_str!("scan/local_paths.rs"),
    r#"
    const _: () = assert!(
        is_in_root(::core::module_path!()),
        "`upwell::finish!()` must be in the root module of the crate"
    );
    const fn is_in_root(module_path: &str) -> bool {
        let path = module_path.as_bytes();
        let mut separators = 0;
        let mut index = 0;
        while index + 1 < path.len() {
            if path[index] == b':' && path[index + 1] == b':' { separators += 1; }
            index += 1;
        }
        separators == 1
    }
    pub(crate) struct Paths<T: ?Sized>(::core::marker::PhantomData<T>);
    impl<T: ?Sized> Paths<T> {
        pub(crate) const LOCAL: usize =
            local_paths(::core::any::type_name::<T>(), ::core::module_path!());
    } }"#
);

/// The types of all marker functions in one crate, by the module of the function.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerTypes(BTreeMap<String, BTreeMap<Marker, Result<TypePath, ResolveError>>>);

impl MarkerTypes {
    /// Reads the output of a build of `compiled` with [`MARKER_COMPILER_ARGS`].
    #[must_use]
    pub fn read(output: &str, compiled: &CompiledCrate) -> Self {
        let signatures = output.lines().filter_map(Signature::parse);
        let mut types = Self::default();

        for signature in signatures {
            let ty = TypePath::from_compiler(signature.ty, compiled, signature.local);
            let module = types.0.entry(signature.module.to_owned()).or_default();

            match module.entry(signature.marker) {
                Entry::Vacant(entry) => {
                    entry.insert(ty);
                }
                Entry::Occupied(mut entry) => {
                    let conflict = conflict(entry.key(), entry.get(), ty);

                    if let Some(error) = conflict {
                        *entry.get_mut() = Err(error);
                    }
                }
            }
        }

        types
    }

    /// The type of one marker function in `module`, such as `orders::admin`.
    pub fn get(&self, module: &str, marker: &Marker) -> Result<&TypePath, ResolveError> {
        let ty = self.0.get(module).and_then(|types| types.get(marker));

        if let Some(ty) = marker.unnameable_type() {
            return Err(ResolveError::Unnameable { ty: ty.to_owned() });
        }

        match ty {
            Some(ty) => ty.as_ref().map_err(Clone::clone),
            None => Err(ResolveError::MissingMarker {
                marker: marker.clone(),
            }),
        }
    }
}

/// Why a marker that was printed twice has no type, if it has none.
fn conflict(
    marker: &Marker,
    first: &Result<TypePath, ResolveError>,
    second: Result<TypePath, ResolveError>,
) -> Option<ResolveError> {
    match (first, second) {
        (Err(_), _) => None,
        (Ok(_), Err(error)) => Some(error),
        (Ok(first), Ok(second)) => (*first != second).then(|| ResolveError::AmbiguousMarker {
            marker: marker.clone(),
            first: first.clone(),
            second,
        }),
    }
}

/// The path of a printed function.
pub(crate) struct FunctionPath<'a> {
    pub(crate) module: &'a str,
    pub(crate) name: &'a str,
}

impl<'a> FunctionPath<'a> {
    pub(crate) fn new(path: &'a str) -> Self {
        let (module, name) = path.rsplit_once("::").unwrap_or(("", path));

        Self { module, name }
    }
}

/// A line such as `fn orders::__upwell_type_x(_1: shop::Order) -> [(); 0] {`.
struct Signature<'a> {
    module: &'a str,
    marker: Marker,
    ty: &'a str,
    local: LocalPaths,
}

impl<'a> Signature<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (path, rest) = line.strip_prefix("fn ")?.split_once("(_1: ")?;
        let (ty, local) = rest.strip_suffix("] {")?.rsplit_once(") -> [(); ")?;
        let FunctionPath { module, name } = FunctionPath::new(path);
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
