//! Arguments shared by every generated subcommand.

/// Shared arguments available before or after every generated subcommand.
#[derive(clap::Args)]
pub struct OutputArgs {
    /// Print detailed registry and lifecycle information.
    #[arg(long, global = true)]
    pub(crate) verbose: bool,
}
