//! The check that a client is given an instance of its own spec.

use crate::SpecDescriptor;

use super::message::Message;

#[cfg(test)]
mod tests;

/// Fails the build when `instance`, the spec of a `SpecInstance`, is not `client`, the spec of the
/// client that is given it.
///
/// # Panics
///
/// When the two are not one spec. The message names both.
#[track_caller]
pub const fn assert_instance(instance: &SpecDescriptor, client: &SpecDescriptor) {
    if instance.is_same_spec(client) {
        return;
    }

    let message = Message::new().with("the `SpecInstance` is of the spec ");
    let message = named(message, instance).with(", but the client is of the spec ");
    let message = named(message, client);

    panic!("{}", message.as_str());
}

/// `message` followed by what tells `spec` apart from others.
const fn named(message: Message, spec: &SpecDescriptor) -> Message {
    message
        .with("`")
        .with(spec.name)
        .with("` (id `")
        .with(spec.id)
        .with("`, version `")
        .with(spec.version)
        .with("`, protocol `")
        .with(spec.protocol)
        .with("`, crate `")
        .with(spec.crate_name)
        .with("`)")
}
