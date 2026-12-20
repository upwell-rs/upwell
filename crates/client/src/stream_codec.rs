//! The per-item stream codecs that let a type own its on-the-wire stream format.
//!
//! Streamed items cross the wire through two orthogonal, single-operation traits:
//! [`StreamEncode`] turns an item into a frame (used wherever a side *sends* —
//! the client for request items, the server for response items) and
//! [`StreamDecode`] turns a frame back into an item (used wherever a side
//! *receives*). Splitting by operation rather than direction means each use site
//! bounds exactly the one it needs, and a type implements only the half it is
//! actually used for.
//!
//! [`encode`](StreamEncode::encode)/[`decode`](StreamDecode::decode) define the
//! per-item format (no default; each implementor provides them);
//! [`into_frames`](StreamEncode::into_frames)/[`from_frames`](StreamDecode::from_frames)
//! lift them to whole-stream framing with overridable defaults that map
//! item-by-item, so a type can additionally control batching, headers, or
//! terminal handling.
//!
//! A blanket [`StreamEncode`] covers every `Serialize` type and a blanket
//! [`StreamDecode`] every `DeserializeOwned` type, via upwell-format's `Postcard` format, so
//! ordinary items stream with zero boilerplate. A type wanting a custom format
//! implements the relevant trait directly — and is then not `Serialize` /
//! `DeserializeOwned`, so it does not overlap the blanket (the same coherence
//! dance as `Responder`/`ResponseError`).

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use futures::{Stream, StreamExt};
use serde::Serialize;
use serde::de::DeserializeOwned;
use upwell_format::{Decode, Encode, Postcard};

use crate::status::{PredefinedCode, StatusCode};

/// A failure encoding a stream item into a wire frame. Carries the `StatusCode`
/// and body the terminating `StreamError` frame will report, mirroring the
/// handler-side error currency so a custom codec can classify its own failures.
#[derive(Debug, Clone)]
pub struct StreamEncodeError {
    pub code: StatusCode,
    pub body: Vec<u8>,
    source: Option<Arc<dyn Error + Send + Sync>>,
}

impl StreamEncodeError {
    /// An `Internal`-coded encode failure with an empty body — the fallback when a
    /// codec has nothing more specific to say.
    pub fn internal() -> Self {
        Self {
            code: StatusCode::from(PredefinedCode::Internal),
            body: Vec::new(),
            source: None,
        }
    }

    /// Attach the underlying cause, returned by [`Error::source`].
    #[must_use]
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Arc::new(source));

        self
    }
}

impl fmt::Display for StreamEncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "stream item encode failed (status {:#010x})",
            self.code.raw()
        )
    }
}

impl Error for StreamEncodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|e| e as _)
    }
}

/// A failure decoding a wire frame back into a stream item.
#[derive(Debug, Clone)]
pub struct StreamDecodeError {
    pub message: String,
    source: Option<Arc<dyn Error + Send + Sync>>,
}

impl StreamDecodeError {
    /// A decode failure with only a message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// Attach the underlying cause, returned by [`Error::source`]. The message is not
    /// changed; include the cause in it if it should be shown.
    #[must_use]
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Arc::new(source));

        self
    }
}

impl fmt::Display for StreamDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stream item decode failed: {}", self.message)
    }
}

impl Error for StreamDecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|e| e as _)
    }
}

/// The send half of a stream item's wire format: how an item becomes frame bytes.
///
/// Bound wherever a side produces stream items — the client for request items, the
/// server for response items. Implement [`encode`](Self::encode) for a custom
/// format; override [`into_frames`](Self::into_frames) to control framing.
pub trait StreamEncode {
    /// Encode one item into its wire frame body.
    fn encode(&self) -> Result<Vec<u8>, StreamEncodeError>;

    /// Lift a stream of items into a stream of wire frames. The default encodes
    /// each item independently; override to batch or reframe.
    fn into_frames<S>(items: S) -> impl Stream<Item = Result<Vec<u8>, StreamEncodeError>> + Send
    where
        S: Stream<Item = Self> + Send + 'static,
        Self: Sized + Send + 'static,
    {
        items.map(|item| item.encode())
    }
}

/// The receive half of a stream item's wire format: how frame bytes become an item.
///
/// Bound wherever a side consumes stream items — the server for request items, the
/// client for response items. Implement [`decode`](Self::decode) for a custom
/// format; override [`from_frames`](Self::from_frames) to match a custom
/// `into_frames`.
pub trait StreamDecode: Sized {
    /// Decode one item from a wire frame body.
    fn decode(bytes: &[u8]) -> Result<Self, StreamDecodeError>;

    /// Lift a stream of inbound wire frames into a stream of items. The default
    /// decodes each frame independently; override to match a custom `into_frames`.
    fn from_frames<S>(frames: S) -> impl Stream<Item = Result<Self, StreamDecodeError>> + Send
    where
        S: Stream<Item = Vec<u8>> + Send + 'static,
        Self: Send + 'static,
    {
        frames.map(|bytes| Self::decode(&bytes))
    }
}

impl<T> StreamEncode for T
where
    T: Serialize,
{
    fn encode(&self) -> Result<Vec<u8>, StreamEncodeError> {
        <Postcard as Encode<T>>::encode(self)
            .map_err(|e| StreamEncodeError::internal().with_source(e))
    }
}

impl<T> StreamDecode for T
where
    T: DeserializeOwned,
{
    fn decode(bytes: &[u8]) -> Result<Self, StreamDecodeError> {
        <Postcard as Decode<T>>::decode(bytes).map_err(|e| {
            let message = match e.source() {
                Some(cause) => format!("{e}: {cause}"),
                None => e.to_string(),
            };

            StreamDecodeError::new(message).with_source(e)
        })
    }
}

#[cfg(test)]
mod tests;
