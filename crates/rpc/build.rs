//! Build-time cfgs for this protocol crate: the registration backend (`upwell_hybrid`) and
//! `upwell_tooling`, which mirrors upwell-app's `tooling` feature.

fn main() {
    upwell_build::configure();
    configure_tooling();
}

/// Activates `upwell_tooling` exactly when upwell-app's `tooling` feature is on.
///
/// The protocol's `PreparedProtocol::tooling` override must follow the feature that defines the
/// hook, not this crate's own `tooling` (a convenience forward that feature unification can leave
/// off while another crate turns upwell-app's on). upwell-app's build script publishes the feature
/// through its `links` metadata as `DEP_UPWELL_APP_TOOLING`.
fn configure_tooling() {
    println!("cargo::rustc-check-cfg=cfg(upwell_tooling)");

    if std::env::var_os("DEP_UPWELL_APP_TOOLING").is_some() {
        println!("cargo::rustc-cfg=upwell_tooling");
    }
}
