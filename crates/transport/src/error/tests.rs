use std::error::Error as _;

use upwell_client::TransportError;

use super::Error;

#[test]
fn closed_maps_to_closed() {
    assert!(matches!(
        TransportError::from(Error::Closed),
        TransportError::Closed
    ));
}

#[test]
fn timeouts_map_to_timed_out_io() {
    let errors = [
        Error::ReadTimeout {
            idle_timeout: std::time::Duration::from_secs(1),
        },
        Error::ControlWriteTimeout {
            timeout: std::time::Duration::from_secs(1),
        },
    ];
    for error in errors {
        match TransportError::from(error) {
            TransportError::Io(io) => assert_eq!(io.kind(), std::io::ErrorKind::TimedOut),
            other => panic!("expected Io, got {other:?}"),
        }
    }
}

#[test]
fn other_variants_keep_their_source() {
    let mapped = TransportError::from(Error::TooManyCalls { max: 4 });
    let source = mapped.source().expect("source is kept");
    assert!(matches!(
        source.downcast_ref::<Error>(),
        Some(Error::TooManyCalls { max: 4 })
    ));
}
