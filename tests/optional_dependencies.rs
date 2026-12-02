//! `Option<T>` is the graceful fallback for a missing dependency: an optional edge resolves like
//! any other edge, so it waits for a present target and orders construction, and only a target
//! nothing provides, or whose qualifier names no provider, resolves to `None`.
//!
//! The apps here register their components explicitly, in both orders, so construction order
//! cannot follow registration order.
#![allow(dead_code)]

use std::sync::Arc;

use upwell::{App, component, injectable};

/// A backend selected by qualifier.
#[injectable]
trait Store: Send + Sync {
    fn name(&self) -> &'static str;
}

/// The store provided under the `disk` qualifier.
#[component(provide = dyn Store, qualifier = "disk")]
struct DiskStore;

impl Store for DiskStore {
    fn name(&self) -> &'static str {
        "disk"
    }
}

/// A concrete component an optional field names.
#[component]
struct Cache;

/// A component whose optional fields name a present concrete target and a present qualified
/// provider.
#[component]
struct Consumer {
    cache: Option<Arc<Cache>>,
    #[qualifier = "disk"]
    disk: Option<Arc<dyn Store>>,
}

/// A component whose optional field names a qualifier no provider carries.
#[component]
struct Unbacked {
    #[qualifier = "absent"]
    store: Option<Arc<dyn Store>>,
}

/// One half of a cycle closed through an optional edge.
#[component]
struct Left {
    right: Option<Arc<Right>>,
}

/// The other half of a cycle closed through an optional edge.
#[component]
struct Right {
    left: Arc<Left>,
}

async fn consumer_first() -> App<()> {
    App::<()>::builder("optional-consumer-first")
        .component::<Consumer>()
        .component::<Cache>()
        .component::<DiskStore>()
        .provider::<DiskStore>()
        .build()
        .await
        .expect("the application builds")
}

async fn targets_first() -> App<()> {
    App::<()>::builder("optional-targets-first")
        .component::<DiskStore>()
        .provider::<DiskStore>()
        .component::<Cache>()
        .component::<Consumer>()
        .build()
        .await
        .expect("the application builds")
}

#[tokio::test]
async fn an_optional_field_on_a_present_target_is_some_whatever_the_registration_order() {
    for app in [consumer_first().await, targets_first().await] {
        let consumer = app
            .container()
            .get::<Consumer>()
            .expect("the consumer builds");

        assert!(consumer.cache.is_some(), "the present concrete target");
        assert_eq!(
            consumer.disk.as_ref().map(|store| store.name()),
            Some("disk"),
            "the present qualified provider"
        );
    }
}

#[tokio::test]
async fn an_optional_field_whose_qualifier_names_no_provider_is_none() {
    let app = App::<()>::builder("optional-unbacked")
        .component::<Unbacked>()
        .component::<DiskStore>()
        .provider::<DiskStore>()
        .build()
        .await
        .expect("an optional edge naming no provider passes validation");

    let unbacked = app
        .container()
        .get::<Unbacked>()
        .expect("the unbacked component builds");

    assert!(unbacked.store.is_none());
}

#[tokio::test]
async fn a_cycle_through_an_optional_edge_is_a_dependency_cycle() {
    let built = App::<()>::builder("optional-cycle")
        .component::<Left>()
        .component::<Right>()
        .build()
        .await;

    let Err(error) = built else {
        panic!("an optional edge does not break a construction cycle");
    };

    assert!(
        error.to_string().contains("dependency cycle"),
        "unexpected error: {error}"
    );
}
