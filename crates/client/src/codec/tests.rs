use std::error::Error as _;

use serde::{Serialize, Serializer};
use upwell_format::{FormatError, FormatId, Json};

use super::{CodecError, Decodes, Encodes, FormatTransport};
use crate::status::{PredefinedCode, StatusCode};

/// A transport whose bodies are JSON.
struct JsonTransport;

impl FormatTransport for JsonTransport {
    type Format = Json;
}

/// A transport that implements `Encodes` by hand, outside the `FormatTransport` blanket.
struct HandWritten;

impl Encodes<u8> for HandWritten {
    fn encode(&self, value: u8) -> Result<Vec<u8>, CodecError> {
        Ok(vec![value])
    }
}

#[test]
fn format_transport_round_trips_through_encodes_and_decodes() {
    let transport = JsonTransport;

    let bytes = Encodes::<Vec<u32>>::encode(&transport, vec![1, 2, 3]).expect("encodes");

    assert_eq!(bytes, b"[1,2,3]");

    let decoded: Vec<u32> = transport.decode(bytes).expect("decodes");

    assert_eq!(decoded, vec![1, 2, 3]);
}

#[test]
fn malformed_body_is_a_bad_input_error() {
    let result: Result<Vec<u32>, CodecError> = JsonTransport.decode(b"not json".to_vec());

    let error = result.expect_err("malformed body must not decode");
    assert_eq!(error.code, StatusCode::from(PredefinedCode::BadInput));
}

#[test]
fn hand_written_encodes_still_compiles() {
    assert_eq!(HandWritten.encode(7).expect("encodes"), vec![7]);
}

#[test]
fn syntax_error_maps_to_bad_input_with_its_display() {
    let source = FormatError::syntax(FormatId::new("json"));
    let message = source.to_string();

    let error = CodecError::from(source);

    assert_eq!(error.code, StatusCode::from(PredefinedCode::BadInput));
    assert_eq!(error.message, message);
}

#[test]
fn other_error_maps_to_internal() {
    let error = CodecError::from(FormatError::other(FormatId::new("json")));

    assert_eq!(error.code, StatusCode::from(PredefinedCode::Internal));
}

/// A value whose `Serialize` impl always fails.
struct Unserializable;

impl Serialize for Unserializable {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom("refused"))
    }
}

#[test]
fn encode_failure_is_internal_and_keeps_its_source() {
    let error = Encodes::<Unserializable>::encode(&JsonTransport, Unserializable)
        .expect_err("serialization must fail");

    assert_eq!(error.code, StatusCode::from(PredefinedCode::Internal));
    assert!(error.source().is_some());
}

#[test]
fn decode_failure_keeps_its_source() {
    let result: Result<Vec<u32>, CodecError> = JsonTransport.decode(b"x".to_vec());

    assert!(result.expect_err("must fail").source().is_some());
}
