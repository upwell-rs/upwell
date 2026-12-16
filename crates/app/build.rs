//! Publishes upwell-app's `tooling` feature to the build scripts of the crates that depend on it.
//!
//! `PreparedProtocol::tooling` exists only under this crate's `tooling` feature. A protocol crate
//! overrides it, so it must compile its override exactly when that hook exists, whichever crate in
//! the graph turned the feature on. Cargo hands `cargo::metadata` from a `links` package to the
//! build scripts of its direct dependents as `DEP_UPWELL_APP_<KEY>`; a protocol's build script
//! turns `DEP_UPWELL_APP_TOOLING` into the `upwell_tooling` cfg and gates its override on that.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    if std::env::var_os("CARGO_FEATURE_TOOLING").is_some() {
        println!("cargo::metadata=tooling=1");
    }
}
