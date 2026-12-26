//! The messages of the checks, put together in a constant.

/// The longest message in bytes. A part that does not fit is left out of the message.
pub(super) const CAPACITY: usize = 512;

/// Whether two strings are equal, in a constant.
pub(super) const fn same(left: &str, right: &str) -> bool {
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
pub(super) struct Message {
    bytes: [u8; CAPACITY],
    len: usize,
}

impl Message {
    /// A message without parts.
    pub(super) const fn new() -> Self {
        Self {
            bytes: [0; CAPACITY],
            len: 0,
        }
    }

    /// Adds `part`, whole or not at all.
    pub(super) const fn with(mut self, part: &str) -> Self {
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

    /// The parts that fit, one after the other.
    pub(super) const fn as_str(&self) -> &str {
        match str::from_utf8(self.bytes.split_at(self.len).0) {
            Ok(message) => message,
            Err(_) => panic!("every part is a whole string"),
        }
    }
}
