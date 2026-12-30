//! Finds the paths in a type that the compiler printed.
//!
//! Generated code runs this at compile time and [`TypePath`](crate::TypePath) runs it on the
//! compiler's output, so both count the paths of a type in the same way. The file uses nothing
//! outside `core`.

/// The most paths one type can have.
pub(crate) const MAX_PATHS: u32 = 32;

/// Words that can stand in a type and are not the start of a path.
const WORDS: &[&str] = &[
    "as", "bool", "char", "const", "dyn", "extern", "f32", "f64", "false", "fn", "for", "i128",
    "i16", "i32", "i64", "i8", "impl", "isize", "mut", "str", "true", "u128", "u16", "u32", "u64",
    "u8", "unsafe", "usize",
];

/// Tells which paths of a type belong to the crate of `module_path`.
///
/// `type_name` is the result of [`core::any::type_name`], in which every path starts with the crate
/// that defines the type. Bit `n` of the result is set when the `n`th path is one of the crate's
/// own.
#[must_use]
pub const fn local_paths(type_name: &str, module_path: &str) -> usize {
    let name = type_name.as_bytes();
    let module = module_path.as_bytes();
    let crate_end = word_end(module, 0);
    let mut local = 0;
    let mut index = 0;
    let mut from = 0;

    while index < MAX_PATHS {
        let Some((start, end)) = next_path(name, from) else {
            break;
        };

        if same(name, start, end, module, crate_end) {
            local |= 1 << index;
        }

        index += 1;
        from = end;
    }

    local
}

/// The position of the first segment of the next path at or after `from`.
pub(crate) const fn next_path(ty: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut start = from;

    while start < ty.len() {
        let literal = literal_end(ty, start);
        let end = word_end(ty, start);

        if literal > start {
            start = literal;
        } else if end == start {
            start += 1;
        } else if starts_path(ty, start, end) {
            return Some((start, end));
        } else {
            start = end;
        }
    }

    None
}

/// The end of the character or string literal that opens at `start`, or `start` if none does.
pub(crate) const fn literal_end(ty: &[u8], start: usize) -> usize {
    let quote = ty[start];
    let mut end = start + 1;

    if quote != b'"' && !opens_character(ty, start) {
        return start;
    }

    while end < ty.len() && ty[end] != quote {
        end += if ty[end] == b'\\' { 2 } else { 1 };
    }

    if end < ty.len() { end + 1 } else { ty.len() }
}

/// Whether a character literal opens at `start`. The quote of a lifetime does not open one.
const fn opens_character(ty: &[u8], start: usize) -> bool {
    let first = start + 1;
    let mut end = start + 2;

    if ty[start] != b'\'' || first >= ty.len() {
        return false;
    }

    while end < ty.len() && ty[end] & 0b1100_0000 == 0b1000_0000 {
        end += 1;
    }

    ty[first] == b'\\' || (end < ty.len() && ty[end] == b'\'')
}

/// Whether the word is the first segment of a path. It is not one after `::` or `'`, as a number
/// or keyword, or as the name in `Item = T`. A module can have the name of a primitive type, so a
/// word before `::` is always one.
const fn starts_path(ty: &[u8], start: usize, end: usize) -> bool {
    let is_continued = start > 0 && matches!(ty[start - 1], b':' | b'\'');
    let is_module = followed_by(ty, end, *b"::");
    let is_binding = followed_by(ty, end, *b" =");

    !ty[start].is_ascii_digit()
        && !is_continued
        && (is_module || !(is_binding || is_reserved(ty, start, end)))
}

const fn followed_by(ty: &[u8], end: usize, next: [u8; 2]) -> bool {
    end + 1 < ty.len() && ty[end] == next[0] && ty[end + 1] == next[1]
}

/// Whether the word is one of [`WORDS`].
const fn is_reserved(ty: &[u8], start: usize, end: usize) -> bool {
    let mut index = 0;

    while index < WORDS.len() {
        let word = WORDS[index].as_bytes();

        if same(ty, start, end, word, word.len()) {
            return true;
        }

        index += 1;
    }

    false
}

const fn word_end(text: &[u8], mut position: usize) -> usize {
    while position < text.len() && is_word(text[position]) {
        position += 1;
    }

    position
}

/// Whether the byte is part of an identifier, a raw identifier or a number.
const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'#') || !byte.is_ascii()
}

/// Whether `text[start..end]` equals the first `length` bytes of `other`.
const fn same(text: &[u8], start: usize, end: usize, other: &[u8], length: usize) -> bool {
    let mut offset = 0;

    if end - start != length {
        return false;
    }

    while offset < length {
        if text[start + offset] != other[offset] {
            return false;
        }

        offset += 1;
    }

    true
}

#[cfg(test)]
mod tests;
