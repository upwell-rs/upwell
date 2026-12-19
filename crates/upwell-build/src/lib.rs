//! Build-script helpers for Upwell framework crates.
//!
//! - [`configure`] registers and activates the `upwell_hybrid` cfg (the registration-backend seam).
//! - [`configure_tooling`] registers and activates the `upwell_tooling` cfg, which mirrors
//!   upwell-app's `tooling` feature. Protocol crates call it from their `build.rs`.
//!
//! # Registration backend
//!
//! The framework registers per-component metadata into distributed slices. On targets whose object
//! format is scarce in custom linker sections — Apple/Mach-O caps them at ~255 per segment — the
//! macros must emit `inventory` registrations (one shared constructor section) instead of `linkme`
//! ones (one custom section per per-type slice). That choice is gated on the `upwell_hybrid`
//! cfg, which this helper registers and conditionally activates.
//!
//! Call [`configure`] from the `build.rs` of any framework crate that either *emits* backend-
//! specific code (the macro crate) or *observes* the registrations and may itself branch on the
//! backend. Because each crate's build script runs for that crate's own compilation, the macro
//! crate (host-compiled) sees the host target and the runtime crates (target-compiled) see the real
//! target — correct for native builds; cross-compiling to a Mach-O target needs the `UPWELL_HYBRID`
//! force (or the `hybrid-registry` feature the macro reads directly).

use std::env;
use std::io::{self, Write};

#[cfg(test)]
mod tests;

/// Registers the `upwell_hybrid` cfg and decides whether to activate it.
///
/// The `UPWELL_HYBRID` environment variable is a **tri-state** override:
/// - unset → *auto*: activate on a linker-section-scarce object format (any Apple/Mach-O target);
/// - a falsey value (`0`, `false`, `off`, `no`, empty) → force **`linkme`** even on Mach-O — the way
///   to opt a macOS build back onto the zero-runtime backend when it stays under the ~255-section cap;
/// - any other value → force **`inventory`** (e.g. cross-compiling to macOS from a non-Apple host,
///   or stress-testing the backend on Linux).
///
/// Registration (`rustc-check-cfg`) always happens, so the cfg is warning-clean whether or not it is
/// active. The macro crate additionally ORs in its own `hybrid-registry` Cargo feature at expansion;
/// that feature only *adds* the inventory backend, so a `linkme` force via this variable holds as
/// long as the feature is left off.
pub fn configure() {
    let mach_o = env::var("CARGO_CFG_TARGET_VENDOR").as_deref() == Ok("apple");
    let enable = match env::var("UPWELL_HYBRID").ok().as_deref() {
        Some("0" | "false" | "off" | "no" | "") => false,
        Some(_) => true,
        None => mach_o,
    };

    println!("cargo::rustc-check-cfg=cfg(upwell_hybrid)");
    println!("cargo::rerun-if-env-changed=UPWELL_HYBRID");

    if enable {
        println!("cargo::rustc-cfg=upwell_hybrid");
    }
}

/// Registers the `upwell_tooling` cfg and activates it exactly when upwell-app's `tooling`
/// feature is on.
///
/// Emits `cargo::rustc-check-cfg=cfg(upwell_tooling)` always, and `cargo::rustc-cfg=upwell_tooling`
/// when the `DEP_UPWELL_APP_TOOLING` variable is set. upwell-app's build script publishes that
/// variable through its `links` metadata whenever the feature is enabled anywhere in the graph.
///
/// A protocol's `PreparedProtocol::tooling` override must follow the feature that defines the hook,
/// not the protocol crate's own `tooling` feature, which feature unification can leave off while
/// another crate turns upwell-app's on. Gate the override on `#[cfg(upwell_tooling)]`.
///
/// The calling crate must list `upwell-app` as a **direct** dependency: Cargo passes `links`
/// metadata only to direct dependents, so a crate that reaches upwell-app only through the
/// `upwell` facade never sees the variable and the cfg stays off.
pub fn configure_tooling() {
    let enabled = env::var_os("DEP_UPWELL_APP_TOOLING").is_some();
    emit_tooling(&mut io::stdout(), enabled).expect("stdout accepts cargo directives");
}

fn emit_tooling(out: &mut impl Write, enabled: bool) -> io::Result<()> {
    writeln!(out, "cargo::rustc-check-cfg=cfg(upwell_tooling)")?;

    if enabled {
        writeln!(out, "cargo::rustc-cfg=upwell_tooling")?;
    }

    Ok(())
}
