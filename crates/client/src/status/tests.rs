//! Tests for the packed `StatusCode` wire form: section isolation, flags and unknown predefined
//! bytes.

use super::*;

/// FR-009: decoding an unrecognized predefined byte is total, never a parse error. An unknown
/// category falls back to `UnknownErrorCode`.
#[test]
fn unknown_predefined_byte_decodes_totally() {
    let code = StatusCode::from_raw(0x007E_0000);

    assert_eq!(code.predefined(), PredefinedCode::UnknownErrorCode);
}

#[test]
fn unknown_predefined_byte_round_trips_through_raw_form() {
    let raw = 0xA57E_CDEF;
    let code = StatusCode::from_raw(raw);

    assert_eq!(code.predefined(), PredefinedCode::UnknownErrorCode);
    assert_eq!(code.raw(), raw);
    assert_eq!(StatusCode::from_raw(code.raw()), code);
}

#[test]
fn unknown_predefined_byte_round_trips_through_serde() {
    let raw = 0xA57E_CDEF;
    let encoded = postcard::to_allocvec(&StatusCode::from_raw(raw))
        .expect("StatusCode serializes with postcard");
    let decoded: StatusCode =
        postcard::from_bytes(&encoded).expect("postcard bytes decode back to StatusCode");

    assert_eq!(decoded.predefined(), PredefinedCode::UnknownErrorCode);
    assert_eq!(decoded.raw(), raw);
}

#[test]
fn default_status_uses_the_default_predefined_wire_byte() {
    let code = StatusCode::default();

    assert_eq!(code.predefined(), PredefinedCode::Empty);
    assert_eq!(code.raw(), 0);
}

/// FR-003: the custom value lives in its own section and cannot reach the others, even at its
/// maximum.
#[test]
fn custom_section_is_isolated() {
    let code = StatusCode::new_with_custom(PredefinedCode::NotFound, Flags::RETRYABLE, 0xABCD);

    assert_eq!(code.custom(), 0xABCD);
    assert_eq!(code.predefined(), PredefinedCode::NotFound);
    assert_eq!(code.flags(), Flags::RETRYABLE);

    let max = StatusCode::new_with_custom(PredefinedCode::NotFound, Flags::empty(), u16::MAX);

    assert_eq!(max.predefined(), PredefinedCode::NotFound);
    assert_eq!(max.custom(), u16::MAX);
}

/// FR-012: a flag is detectable on its own and leaves other sections alone.
#[test]
fn flags_are_testable_and_isolated() {
    let code = StatusCode::new_with_custom(PredefinedCode::BadInput, Flags::RETRYABLE, 7);

    assert!(code.contains(Flags::RETRYABLE));
    assert_eq!(code.predefined(), PredefinedCode::BadInput);
    assert_eq!(code.custom(), 7);
}

#[test]
fn round_trips_through_packed_wire_form() {
    let code = StatusCode::new_with_custom(PredefinedCode::Unauthorized, Flags::RETRYABLE, 0x1234);

    assert_eq!(StatusCode::from_raw(code.raw()), code);
}
