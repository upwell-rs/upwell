//! Shared codegen for `#[hook(Kind)]` methods, used by `#[methods]` and `#[handlers]`.
//!
//! A hook is an `async` method — optionally taking `&self` — whose parameters are the
//! kind's inputs (each a `HookParam<Kind>`, e.g. `CfgNext<T>` for `ConfigReload`), targeted
//! by an optional per-parameter `#[config("path")]`. Each hook is compiled to a deps
//! reporter and an erased call, registered into the type's `{Type}Hooks` slice. Component
//! dependencies are NOT parameters — a hook reaches them through `&self`.

mod generate;
mod parse;

pub use generate::generate_hook;
pub use parse::{HookAttr, HookInfo, parse_hook, parse_hook_attr};

#[cfg(test)]
mod tests;
