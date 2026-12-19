//! The error currency of a client call: [`ClientError`] and the [`ErrorBody`] a remote error
//! carries.
//!
//! These are protocol-neutral, so they live in the contract crate.

use std::marker::PhantomData;

use crate::TransportError;
use crate::codec::{CodecError, Decodes};

/// Marker for an error body whose payload type is not known statically (the generic call
/// path). Typed clients substitute the method's declared error type.
#[derive(Debug, Clone, Copy)]
pub struct Raw;

/// `Send`/`Sync`-preserving phantom marker that doesn't bind its type to the owning struct
/// (the markers are only carried for type inference).
type Variance<T> = PhantomData<fn() -> T>;

/// The client mirror of the server's error response: a protocol-defined status `S` plus the raw
/// error body bytes. The status is opaque to the framework (the protocol picks `S`; RPC uses its
/// packed `transport::StatusCode`, HTTP uses `http::StatusCode`) — only the caller interprets it.
/// The body is deserialized into `T` lazily and best-effort, so a body the handler serialized as a
/// different type (or as raw, non-postcard bytes) degrades to a failed `deserialize` while
/// `code`/`raw` stay usable.
pub struct ErrorBody<S, T = Raw> {
    code: S,
    body: Vec<u8>,
    _marker: Variance<T>,
}

impl<S, T> ErrorBody<S, T> {
    /// Wraps a status and raw body bytes. Public so protocol impls can build it.
    pub fn new(code: S, body: Vec<u8>) -> Self {
        Self {
            code,
            body,
            _marker: PhantomData,
        }
    }

    /// The protocol-defined status. Opaque to the framework; the caller interprets it.
    pub fn code(&self) -> S
    where
        S: Copy,
    {
        self.code
    }

    pub fn raw(&self) -> &[u8] {
        &self.body
    }

    pub fn into_raw(self) -> Vec<u8> {
        self.body
    }

    /// Decodes the error body with the protocol transport that produced the call.
    ///
    /// Error bodies deliberately remain raw until the caller asks for `T`: the status is useful
    /// even when a server returned a fallback body or a body encoded by a different handler. Pass
    /// the same transport/backend used for the request so decoding follows that protocol's codec
    /// (postcard for RPC, JSON for the bundled HTTP clients, or a custom codec).
    ///
    /// A decoding failure does not modify this value; [`code`](Self::code) and
    /// [`raw`](Self::raw) remain available for fallback handling.
    pub fn deserialize<D>(&self, decoder: &D) -> Result<T, CodecError>
    where
        D: Decodes<T>,
    {
        decoder.decode(self.body.clone())
    }

    /// Consumes this error body and decodes it with the protocol transport that produced the call.
    /// Unlike [`deserialize`](Self::deserialize), this avoids cloning the raw bytes.
    pub fn into_deserialized<D>(self, decoder: &D) -> Result<T, CodecError>
    where
        D: Decodes<T>,
    {
        decoder.decode(self.body)
    }

    /// Re-types the body marker without touching the bytes (or the status), e.g. to attach a known
    /// body type to an otherwise [`Raw`] error.
    pub fn cast<U>(self) -> ErrorBody<S, U> {
        ErrorBody::new(self.code, self.body)
    }
}

impl<S: Clone, T> Clone for ErrorBody<S, T> {
    fn clone(&self) -> Self {
        Self::new(self.code.clone(), self.body.clone())
    }
}

impl<S: std::fmt::Debug, T> std::fmt::Debug for ErrorBody<S, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorBody")
            .field("code", &self.code)
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Everything that can go wrong on a client call. Generic over the error body type `E` so
/// typed clients surface an [`ErrorBody<E>`] with a ready [`deserialize`](ErrorBody::deserialize);
/// the generic path leaves it [`Raw`].
///
/// Debug/Display/Error are implemented by hand so no bound is placed on `E` (it lives only as
/// a phantom marker inside [`ErrorBody`]).
#[non_exhaustive]
#[must_use]
pub enum ClientError<S, E = Raw> {
    Transport(TransportError),
    Encode(String),
    Decode(String),
    Remote(ErrorBody<S, E>),
    /// An HTTP-style redirect response surfaced without following it automatically.
    Redirect {
        /// Protocol-defined redirect status.
        status: S,
        /// Redirect destination when the response supplied one.
        location: Option<String>,
        /// Raw redirect response body.
        body: Vec<u8>,
    },
    ConnectionClosed,
    /// A request awaited its reply longer than the configured timeout — the call is abandoned
    /// (its pending slot dropped) rather than blocking until the connection eventually closes.
    Timeout,
}

impl<S> ClientError<S, Raw> {
    /// Re-types an untyped error's body marker (keeping its status `S`); used by generated clients
    /// to attach their declared error type.
    pub fn typed<E>(self) -> ClientError<S, E> {
        retype(self)
    }
}

impl<S, E> ClientError<S, E> {
    /// Returns redirect response details without consuming the error.
    pub fn redirect(&self) -> Option<(&S, Option<&str>, &[u8])> {
        match self {
            Self::Redirect {
                status,
                location,
                body,
            } => Some((status, location.as_deref(), body)),
            _ => None,
        }
    }
}

impl<S: std::fmt::Debug, E> std::fmt::Debug for ClientError<S, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Transport(e) => f.debug_tuple("Transport").field(e).finish(),

            ClientError::Encode(s) => f.debug_tuple("Encode").field(s).finish(),

            ClientError::Decode(s) => f.debug_tuple("Decode").field(s).finish(),

            ClientError::Remote(b) => f.debug_tuple("Remote").field(b).finish(),
            ClientError::Redirect {
                status,
                location,
                body,
            } => f
                .debug_struct("Redirect")
                .field("status", status)
                .field("location", location)
                .field("body_len", &body.len())
                .finish(),

            ClientError::ConnectionClosed => f.write_str("ConnectionClosed"),

            ClientError::Timeout => f.write_str("Timeout"),
        }
    }
}

impl<S: std::fmt::Debug, E> std::fmt::Display for ClientError<S, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::Transport(e) => write!(f, "transport: {e}"),

            ClientError::Encode(s) => write!(f, "encoding request: {s}"),

            ClientError::Decode(s) => write!(f, "decoding response: {s}"),

            ClientError::Remote(b) => write!(f, "remote error (status {:?})", b.code),
            ClientError::Redirect {
                status, location, ..
            } => write!(
                f,
                "redirect response (status {status:?}, location {})",
                location.as_deref().unwrap_or("<missing>")
            ),

            ClientError::ConnectionClosed => write!(f, "connection closed before response"),

            ClientError::Timeout => write!(f, "timed out waiting for response"),
        }
    }
}

impl<S: std::fmt::Debug, E> std::error::Error for ClientError<S, E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ClientError::Transport(e) => Some(e),

            _ => None,
        }
    }
}

impl<S, E> From<TransportError> for ClientError<S, E> {
    fn from(e: TransportError) -> Self {
        ClientError::Transport(e)
    }
}

/// Re-labels an untyped error onto a typed error of the same shape, preserving its status `S`. The
/// only arm carrying `E` is `Remote`, whose body bytes are re-marked, not re-decoded. Used by
/// protocol impls and generated clients.
pub fn retype<S, E>(err: ClientError<S, Raw>) -> ClientError<S, E> {
    match err {
        ClientError::Transport(e) => ClientError::Transport(e),

        ClientError::Encode(s) => ClientError::Encode(s),

        ClientError::Decode(s) => ClientError::Decode(s),

        ClientError::Remote(b) => ClientError::Remote(b.cast()),
        ClientError::Redirect {
            status,
            location,
            body,
        } => ClientError::Redirect {
            status,
            location,
            body,
        },

        ClientError::ConnectionClosed => ClientError::ConnectionClosed,

        ClientError::Timeout => ClientError::Timeout,
    }
}

#[cfg(test)]
mod tests;
