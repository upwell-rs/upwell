use std::error::Error as _;

use super::{StreamDecode, StreamEncode};

#[test]
fn truncated_frame_error_carries_postcards_detail_and_source() {
    let bytes = StreamEncode::encode(&"hello".to_string()).expect("encodes");

    let error = <String as StreamDecode>::decode(&bytes[..2]).expect_err("truncated frame");

    assert!(error.message.contains("end of buffer"), "{}", error.message);
    assert!(error.source().is_some());
}
