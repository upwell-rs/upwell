#![allow(dead_code)]

//! An eager component reaches a transient component only in the scope it builds it in (#128): a
//! transient an eager job component builds is not built by every opening of every other scope it
//! is requested from, so the JSON-WS endpoint, whose handlers never request it, need not seed
//! what it needs. A transient can require a scoped seed only over an edge scope validation
//! exempts, such as a `Dynamic` one.

use std::sync::Arc;

use upwell::Dynamic;
use upwell::prelude::*;
use upwell::scope::{Root, Transient};
use upwell_axum::CodecError;
use upwell_axum::prelude::*;
use upwell_axum_json_ws::prelude::*;
use upwell_axum_stomp::StompAuthenticationError;
use upwell_axum_stomp::prelude::*;
use upwell_test_utils::TestEnvironment;

app! {
    /// Generated host for the transient eager-reach test.
    app EagerTransientReachApplication {
        name: "eager-transient-reach-test",
        protocol: upwell_axum::Axum,
    }
}

/// A background job the application opens itself.
#[scope(parents = [Root])]
pub struct Job;

/// Who a job or a connection runs as.
#[context(scopes = [Job, WebsocketConnection])]
#[derive(Clone)]
struct Identity {
    subject: String,
}

/// Needs the identity of whichever scope requests it.
#[component(scope = Transient)]
struct Keyring {
    identity: Dynamic<Identity>,
}

/// Built on every job opening with the job's keyring.
#[component(scope = Job, eager)]
struct JobGate {
    keyring: Arc<Keyring>,
}

/// A STOMP request for the keyring's subject.
#[dto]
struct Ask {}

/// The STOMP controller, the only entry that requests a keyring in a connection.
#[controller(ws = Stomp)]
struct StompKeyring {}

#[handlers(ws = Stomp)]
impl StompKeyring {
    #[message("/app/keyring")]
    async fn keyring(
        &self,
        _ask: Ask,
        Inject(keyring): Inject<Arc<Keyring>>,
    ) -> Result<String, CodecError> {
        Ok(keyring.identity.subject.clone())
    }
}

/// A JSON-WS controller that injects nothing.
#[controller(ws = JsonWs)]
struct JsonPing;

#[handlers(ws = JsonWs)]
impl JsonPing {
    #[message("ping")]
    async fn ping(&self) -> u32 {
        0
    }
}

#[tokio::test]
async fn an_eager_job_component_reaches_a_transient_only_in_its_own_scope() {
    let environment = TestEnvironment::new("upwell-http-eager-transient-reach-");
    let stomp = StompConfig::default()
        .with_authenticator(|connect: StompConnect| async move {
            let subject = connect
                .login()
                .ok_or_else(|| StompAuthenticationError::new("a login is required"))?
                .to_owned();

            Ok(
                StompAuthenticated::new(StompPrincipal::authenticated(subject.as_str()))
                    .seed(Identity { subject }),
            )
        })
        .provides_seed::<Identity>();

    EagerTransientReachApplication::builder()
        .expect("app builder")
        .config_source(environment.config())
        .directories(environment.directories())
        .provides_seed::<Identity, Job>()
        .register_ws_with::<Stomp>("/stomp", stomp)
        .register_ws::<JsonWs>("/json")
        .build()
        .await
        .expect("JSON-WS handlers never request a keyring");
}

#[tokio::test]
async fn the_endpoint_requesting_the_transient_must_still_seed_its_identity() {
    let environment = TestEnvironment::new("upwell-http-eager-transient-reach-");

    let Err(error) = EagerTransientReachApplication::builder()
        .expect("app builder")
        .config_source(environment.config())
        .directories(environment.directories())
        .provides_seed::<Identity, Job>()
        .register_ws::<Stomp>("/stomp")
        .register_ws::<JsonWs>("/json")
        .build()
        .await
    else {
        panic!("a STOMP message builds a keyring without an identity");
    };
    let message = error.to_string();

    assert!(message.contains("Keyring"), "{message}");
    assert!(message.contains("/stomp"), "{message}");
}
