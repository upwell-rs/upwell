//! Typed generated CLI command implementations.

mod database_migrate;
mod inspect_registry;
mod output_args;

pub use database_migrate::DatabaseMigrateCommand;
pub use inspect_registry::InspectRegistryCommand;
pub use output_args::OutputArgs;
