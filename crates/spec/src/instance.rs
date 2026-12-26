//! Which implementation of a spec a client calls.

use crate::SpecDescriptor;

#[cfg(test)]
mod tests;

/// One implementation of a spec, as its clients know it: the spec and the address the
/// implementation is registered under.
///
/// The address is what the `impl` block gives with the key of its protocol, such as `id = ".."` or
/// `path = ".."`. The framework never reads it: an RPC protocol may take it as the name of a
/// service, and an HTTP protocol as the base path under which the spec's own operation paths are
/// mounted. A server and its clients agree when both form an operation's address from the same one.
///
/// Every generated client `<Trait>ClientAt<.., I, C, H = C>` has an instance `I` as a parameter.
/// `<Trait>Client<.., C, H = C>` is that client for an implementation without an address of its own,
/// which has the spec's id.
///
/// A client is of one spec, and building it for an instance of another is a build error, from `new`
/// and from [`SpecClient::over`](crate::SpecClient::over). One spec means the same id, version,
/// protocol, crate name and name. The error comes with code generation, so `cargo check` does not
/// report it.
///
/// The `impl` block's macro writes the instance and names the client with `client = ..`:
///
/// ```ignore
/// #[handlers(id = "users", client = pub UsersClient)]
/// impl Crud<User> for Users { .. }
/// ```
///
/// A crate that cannot see the `impl` block names its client through an instance written by hand:
///
/// ```ignore
/// pub struct Users;
///
/// impl SpecInstance for Users {
///     const SPEC: &'static SpecDescriptor = &crud::SPEC;
///     const ADDRESS: &'static str = "users";
/// }
///
/// pub type UsersClient<C, H = C> = CrudClientAt<User, Users, C, H>;
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not say which implementation of a spec to call",
    label = "not a `SpecInstance`"
)]
pub trait SpecInstance {
    /// The spec that is implemented.
    const SPEC: &'static SpecDescriptor;

    /// The address of the implementation. Without one of its own it is the spec's id.
    const ADDRESS: &'static str = Self::SPEC.id;
}
