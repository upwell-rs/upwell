//! The message-body serialization seam, shared by client and server protocol code.
//!
//! The framework never assumes a serialization format. A protocol declares which message
//! types it can carry by implementing [`Encodes<T>`] / [`Decodes<T>`] for them — typically a
//! blanket `impl<T: Serialize> Encodes<T>` (postcard/JSON), or `impl<T: Archive> Encodes<T>`
//! (rkyv), etc. Capability methods (client calls, server handlers) are bound on these, so a
//! message a protocol cannot serialize is a compile error — protocol-defined, never assumed.
//!
//! Both directions are split (mirroring the per-direction stream codecs) so each use site
//! bounds exactly the one it needs: a client encodes requests and decodes responses; a server
//! does the reverse.

use std::sync::Arc;

use upwell_format::{Decode, Encode, Format, FormatError, FormatErrorKind};

use crate::status::{PredefinedCode, StatusCode};

/// A body encode/decode failure. Carries a [`StatusCode`] (so a server can map it onto an
/// error response — a decode failure is `BadInput`) and a human-readable message.
#[must_use]
#[derive(Debug, Clone)]
pub struct CodecError {
    pub code: StatusCode,
    pub message: String,
    source: Option<Arc<FormatError>>,
}

impl CodecError {
    /// A `BadInput`-coded failure — the usual classification for a body that did not
    /// encode/decode.
    pub fn bad_input(message: impl Into<String>) -> Self {
        Self {
            code: StatusCode::from(PredefinedCode::BadInput),
            message: message.into(),
            source: None,
        }
    }

    /// An `Internal`-coded failure, for an encode error that is the local side's fault.
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: StatusCode::from(PredefinedCode::Internal),
            message: message.into(),
            source: None,
        }
    }
}

impl std::fmt::Display for CodecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CodecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_deref().map(|e| e as _)
    }
}

/// A protocol can encode a `T` (a request, response, or stream item) into a wire body.
/// Implemented by a protocol for the message types it supports.
pub trait Encodes<T>: Send + Sync {
    fn encode(&self, value: T) -> Result<Vec<u8>, CodecError>;
}

/// A protocol can decode a `T` (a request, response, or stream item) from a wire body.
pub trait Decodes<T>: Send + Sync {
    fn decode(&self, body: Vec<u8>) -> Result<T, CodecError>;
}

impl From<FormatError> for CodecError {
    /// Maps a syntax, data or unsupported failure to [`CodecError::bad_input`] and every
    /// other kind to [`CodecError::internal`]. The message is the error's `Display`, which
    /// never contains the payload.
    fn from(error: FormatError) -> Self {
        let message = error.to_string();
        let bad_input = matches!(
            error.kind(),
            FormatErrorKind::Syntax | FormatErrorKind::Data | FormatErrorKind::Unsupported
        );
        let mut mapped = if bad_input {
            Self::bad_input(message)
        } else {
            Self::internal(message)
        };

        mapped.source = Some(Arc::new(error));

        mapped
    }
}

/// A protocol whose message bodies are one [`upwell_format::Format`].
///
/// Implementing it gives the protocol [`Encodes<T>`] for every `T` the format can
/// [`Encode`] and [`Decodes<T>`] for every `T` it can [`Decode`]. A protocol that
/// implements [`Encodes`] / [`Decodes`] by hand keeps working: such a type does not
/// implement `FormatTransport`, so it does not overlap the blanket impls.
pub trait FormatTransport {
    /// The format every body is encoded in.
    type Format: Format;
}

impl<P, T> Encodes<T> for P
where
    P: FormatTransport + Send + Sync,
    P::Format: Encode<T>,
{
    fn encode(&self, value: T) -> Result<Vec<u8>, CodecError> {
        // An encode failure is the local side's fault, whatever kind the format reports.
        <P::Format as Encode<T>>::encode(&value).map_err(|error| {
            let mut mapped = CodecError::internal(error.to_string());
            mapped.source = Some(Arc::new(error));

            mapped
        })
    }
}

impl<P, T> Decodes<T> for P
where
    P: FormatTransport + Send + Sync,
    P::Format: Decode<T>,
{
    fn decode(&self, body: Vec<u8>) -> Result<T, CodecError> {
        <P::Format as Decode<T>>::decode(&body).map_err(CodecError::from)
    }
}

#[cfg(test)]
mod tests;
