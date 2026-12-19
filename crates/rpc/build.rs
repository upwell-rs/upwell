//! Build-time cfgs for this protocol crate: the registration backend (`upwell_hybrid`) and
//! `upwell_tooling`, which mirrors upwell-app's `tooling` feature.

fn main() {
    upwell_build::configure();
    upwell_build::configure_tooling();
}
