//! The check that a method with context parameters is an operation of its spec.

use crate::SpecDescriptor;

use super::message::{Message, same};

#[cfg(test)]
mod tests;

/// Fails the build when `method` is not an operation of `spec`, which the source names `path`.
///
/// # Panics
///
/// When the spec has no operation of that name. The message names both.
#[track_caller]
pub const fn assert_operation(spec: &SpecDescriptor, path: &str, method: &str) {
    let mut index = 0;

    while index < spec.ops.len() {
        if same(spec.ops[index].name, method) {
            return;
        }

        index += 1;
    }

    let message = Message::new()
        .with("`")
        .with(method)
        .with("` is not an operation of the spec `")
        .with(path)
        .with("`, so it cannot have context parameters");

    panic!("{}", message.as_str());
}
