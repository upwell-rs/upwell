//! The marker that a call context can carry an operation.

use crate::__private::Sealed;
use crate::Operation;

/// Marks that the call context `C`, such as a client's transport, can carry the operation `Self`.
///
/// It asserts that `C` has the capability the operation's client method calls and the codecs of
/// its types. So shared client code can demand that of a generic parameter, as in
/// `Record: CallableWith<C>`, and an unfit transport is an error where that code is used.
///
/// It does not by itself make the client method callable in generic code: the method keeps its
/// bounds on the protocol's capability traits, which a caller that is generic over `C` repeats.
///
/// The trait is sealed. `#[spec]` implements it for the marker of every operation with a client
/// method, and no other code can, so it may gain methods with a default body.
pub trait CallableWith<C: ?Sized>: Operation + Sealed<C> {}
