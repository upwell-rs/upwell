use thiserror::Error;

/// Errors produced by transport implementations.
#[derive(Debug, Error)]
pub enum Error {
    #[error("transport is closed")]
    Closed,

    #[error("transport io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("frame too large: {len} bytes exceeds maximum of {max}")]
    FrameTooLarge { len: usize, max: usize },

    #[error("unable to allocate storage for a {len}-byte frame")]
    FrameAllocation { len: usize },

    #[error("frame read made no progress for {idle_timeout:?}")]
    ReadTimeout { idle_timeout: std::time::Duration },

    #[error("connection exceeded its limit of {max} in-flight calls")]
    TooManyCalls { max: usize },

    #[error("peer reused active call id {id}")]
    DuplicateCallId { id: crate::frame::CallId },

    #[error("timed out after {timeout:?} writing a control frame; connection is poisoned")]
    ControlWriteTimeout { timeout: std::time::Duration },

    #[error("connection exceeded its limit of {max} control response tasks")]
    ControlTasksSaturated { max: usize },

    #[error("transport control task failed: {0}")]
    ControlTask(String),

    #[error("unexpected message type")]
    UnexpectedMessage,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<Error> for upwell_client::TransportError {
    /// Narrows a wire-transport failure to the client's minimal error. Closed, I/O and
    /// serialization failures keep their variant; read and control-write timeouts become an
    /// I/O error of kind `TimedOut`; every other failure is kept whole as the source of
    /// [`TransportError::Other`](upwell_client::TransportError::Other), so callers can
    /// downcast it back to [`Error`].
    fn from(error: Error) -> Self {
        match error {
            Error::Closed => Self::Closed,
            Error::Io(error) => Self::Io(error),
            Error::Serialization(message) => Self::Serialization(message),
            Error::ReadTimeout { .. } | Error::ControlWriteTimeout { .. } => {
                Self::Io(std::io::Error::new(std::io::ErrorKind::TimedOut, error))
            }
            Error::FrameTooLarge { .. }
            | Error::FrameAllocation { .. }
            | Error::TooManyCalls { .. }
            | Error::DuplicateCallId { .. }
            | Error::ControlTasksSaturated { .. }
            | Error::ControlTask(_)
            | Error::UnexpectedMessage => Self::other(error),
        }
    }
}

#[cfg(test)]
mod tests;

impl<S, E> From<Error> for upwell_client::ClientError<S, E> {
    fn from(error: Error) -> Self {
        Self::Transport(error.into())
    }
}
