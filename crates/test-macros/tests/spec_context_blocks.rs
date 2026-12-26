//! Where a block with context parameters may stand, for which type, and what its bodies see.

use std::sync::Arc;

use upwell_test_macros::test_handlers;
use upwell_test_utils::protocol::TestPeer;
use upwell_test_utils::protocol::spec::{Inject, TestSpecCall, TestTransport, with_session};

/// Two specs whose traits have the same name, and one with an associated type.
mod specs {
    /// The specs of a first module.
    pub mod first {
        use upwell_test_macros::test_spec;

        /// Answers with the peer of the call.
        #[test_spec]
        pub trait PeerApi {
            /// The peer's id.
            #[op]
            async fn peer(&self) -> u64;
        }
    }

    /// The specs of a second module.
    pub mod second {
        use upwell_test_macros::test_spec;

        /// Answers with the peer of the call, as text.
        #[test_spec(id = "text_peer_api")]
        pub trait PeerApi {
            /// The peer's id.
            #[op]
            async fn peer(&self) -> String;
        }
    }

    /// The specs of a third module.
    pub mod typed {
        use upwell_test_macros::test_spec;

        /// Answers with what an implementation reads from a type of its own.
        #[test_spec]
        pub trait TypedApi {
            /// What the answer is read from.
            type Entry;

            /// The peer's id, by way of an entry.
            #[op]
            async fn entry(&self) -> u64;

            /// The peer's id, by way of the other operation.
            #[op]
            async fn same(&self) -> u64;
        }
    }
}

/// Implements every spec, two of them by the same path.
struct Service;

/// The implementation of the first spec.
mod first {
    use super::specs::first::PeerApi;
    use super::{Service, TestPeer, test_handlers};

    #[test_handlers]
    impl PeerApi for Service {
        async fn peer(&self, #[context] peer: TestPeer) -> u64 {
            peer.id
        }
    }
}

/// The implementation of the second spec.
mod second {
    use super::specs::second::PeerApi;
    use super::{Service, TestPeer, test_handlers};

    #[test_handlers]
    impl PeerApi for Service {
        async fn peer(&self, #[context] peer: TestPeer) -> String {
            peer.id.to_string()
        }
    }
}

#[test_handlers]
#[expect(
    unused_variables,
    reason = "the lint levels of a block hold for its bodies"
)]
impl specs::typed::TypedApi for Service {
    type Entry = TestPeer;

    async fn entry(&self, #[context] peer: TestPeer) -> u64 {
        let entry: Self::Entry = peer;

        entry.id
    }

    async fn same(&self, #[context] peer: TestPeer) -> u64 {
        self.entry().await
    }
}

/// A type of the standard library implements a spec of this crate.
#[test_handlers]
impl specs::first::PeerApi for String {
    async fn peer(&self, Inject(peer): Inject<TestPeer>) -> u64 {
        peer.id + self.len() as u64
    }
}

#[tokio::test]
async fn a_type_of_another_crate_takes_context_parameters() {
    with_session("spec-context-blocks", async |session| {
        let peer = session.peer().id;
        let transport = TestTransport::serving(Arc::new("four".to_owned()), session);
        let answer = specs::first::PeerApiClient::new(transport).peer(()).await;

        assert_eq!(answer.expect("the string answers"), peer + 4);
    })
    .await;
}

#[tokio::test]
async fn specs_named_by_the_same_path_in_two_modules_split_for_one_type() {
    with_session("spec-context-blocks", async |session| {
        let mut cx = TestSpecCall::open(&session)
            .await
            .expect("the call's scope opens");
        let first = specs::first::PeerApi::__upwell_call_peer(&Service, &mut cx).await;
        let second = specs::second::PeerApi::__upwell_call_peer(&Service, &mut cx).await;

        assert_eq!(first, session.peer().id);
        assert_eq!(second, first.to_string());
    })
    .await;
}

#[tokio::test]
async fn a_body_names_the_types_and_operations_of_a_spec_that_is_not_imported() {
    with_session("spec-context-blocks", async |session| {
        let peer = session.peer().id;
        let transport = TestTransport::serving(Arc::new(Service), session);
        let answer = specs::typed::TypedApiClient::new(transport).same(()).await;

        assert_eq!(answer.expect("the service answers"), peer);
    })
    .await;
}
