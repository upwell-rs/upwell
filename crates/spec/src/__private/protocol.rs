//! The check that an implementation is registered with the protocol its spec is written for.

use crate::SpecDescriptor;

#[cfg(test)]
mod tests;

/// The longest message in bytes. A part that does not fit is left out of the message.
const CAPACITY: usize = 512;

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

/// Whether two strings are equal, in a constant.
const fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut index = 0;

    if left.len() != right.len() {
        return false;
    }

    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }

        index += 1;
    }

    true
}

/// A message put together in a constant, where nothing is formatted.
struct Message {
    bytes: [u8; CAPACITY],
    len: usize,
}

impl Message {
    const fn new() -> Self {
        Self {
            bytes: [0; CAPACITY],
            len: 0,
        }
    }

    /// Adds `part`, whole or not at all.
    const fn with(mut self, part: &str) -> Self {
        let part = part.as_bytes();
        let mut index = 0;

        if part.len() > CAPACITY - self.len {
            return self;
        }

        while index < part.len() {
            self.bytes[self.len + index] = part[index];
            index += 1;
        }

        self.len += part.len();

        self
    }

    const fn as_str(&self) -> &str {
        match str::from_utf8(self.bytes.split_at(self.len).0) {
            Ok(message) => message,
            Err(_) => panic!("every part is a whole string"),
        }
    }
}
