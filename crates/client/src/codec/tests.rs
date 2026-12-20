use upwell_format::{FormatError, FormatId, Json};

use super::{CodecError, Decodes, Encodes, FormatTransport};
use crate::status::{PredefinedCode, StatusCode};

struct JsonTransport;

impl FormatTransport for JsonTransport {
    type Format = Json;
}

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
    let decoded: Vec<u32> = transport.decode(bytes.clone()).expect("decodes");

    assert_eq!(bytes, b"[1,2,3]");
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
