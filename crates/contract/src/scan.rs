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
        if !is_word(ty[start]) {
            start += 1;
            continue;
        }

        let end = word_end(ty, start);

        if starts_path(ty, start, end) {
            return Some((start, end));
        }

        start = end;
    }

    None
}

/// Whether the word is the first segment of a path. It is not one after `::`, `'` or `"`, as a
/// number or keyword, or as the name in `Item = T`.
const fn starts_path(ty: &[u8], start: usize, end: usize) -> bool {
    if ty[start].is_ascii_digit() || (start > 0 && matches!(ty[start - 1], b':' | b'\'' | b'"')) {
        return false;
    }

    let is_binding = end + 1 < ty.len() && ty[end] == b' ' && ty[end + 1] == b'=';
    let mut index = 0;

    while index < WORDS.len() {
        let word = WORDS[index].as_bytes();

        if same(ty, start, end, word, word.len()) {
            return false;
        }

        index += 1;
    }

    !is_binding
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
    if end - start != length {
        return false;
    }

    let mut offset = 0;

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
