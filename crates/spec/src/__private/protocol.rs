//! The check that an implementation is registered with the protocol its spec is written for.

use crate::SpecDescriptor;

use super::message::{Message, same};

#[cfg(test)]
mod tests;

/// Fails the build when `spec`, which the source names `path`, is not a spec of `protocol`.
///
/// # Panics
///
/// When the spec has another protocol. The message names both.
#[track_caller]
pub const fn assert_protocol(spec: &SpecDescriptor, path: &str, protocol: &str) {
    if same(spec.protocol, protocol) {
        return;
    }

    let message = Message::new()
        .with("`")
        .with(path)
        .with("` is a spec of the protocol `")
        .with(spec.protocol)
        .with("`, not `")
        .with(protocol)
        .with("`");

    panic!("{}", message.as_str());
}
