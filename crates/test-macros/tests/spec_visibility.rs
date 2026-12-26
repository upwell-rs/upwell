//! Specs with a restricted visibility: the trait, its module, its markers and its client are as
//! visible as the trait says, in the module that encloses the spec's.

use upwell::spec::Operation;

/// A module two levels above the specs.
mod outer {
    /// The module of the specs.
    pub mod specs {
        use upwell_test_macros::test_spec;

        /// A spec the whole crate sees.
        #[test_spec]
        #[allow(dead_code)]
        pub(crate) trait CrateApi {
            #[op]
            async fn run(&self);
        }

        /// A spec only the enclosing module sees.
        #[test_spec]
        #[allow(dead_code)]
        pub(super) trait SuperApi {
            #[op]
            async fn run(&self);
        }

        /// A spec a named module sees.
        #[test_spec]
        #[allow(dead_code)]
        pub(in crate::outer) trait InApi {
            #[op]
            async fn run(&self);
        }

        /// A spec a module named from here sees.
        #[test_spec]
        #[allow(dead_code)]
        pub(in super::super) trait RelativeApi {
            #[op]
            async fn run(&self);
        }
    }

    /// Implements the specs that are visible here.
    struct Service;

    impl specs::SuperApi for Service {
        async fn run(&self) {}
    }

    impl specs::InApi for Service {
        async fn run(&self) {}
    }

    /// The operation and spec of the marker, and the spec's own id, of each spec seen from here.
    pub fn described() -> [[&'static str; 3]; 2] {
        [
            super::described::<specs::super_api::Run>(specs::super_api::SPEC.id),
            super::described::<specs::in_api::Run>(specs::in_api::SPEC.id),
        ]
    }

    /// Calls the operations through their traits.
    pub async fn call() {
        specs::SuperApi::run(&Service).await;
        specs::InApi::run(&Service).await;
    }

    /// The clients are nameable where the traits are.
    #[cfg(feature = "client")]
    #[allow(dead_code)]
    type Clients<C> = (specs::SuperApiClient<C>, specs::InApiClient<C>);
}

use outer::specs;

/// The clients are nameable where the traits are.
#[cfg(feature = "client")]
#[allow(dead_code)]
type Clients<C> = (specs::CrateApiClient<C>, specs::RelativeApiClient<C>);

/// The name of the operation `O`, the id of its spec, and `id`.
fn described<O: Operation>(id: &'static str) -> [&'static str; 3] {
    [O::NAME, O::SPEC.id, id]
}

#[test]
fn a_spec_the_crate_sees_is_used_from_a_parent_module() {
    assert_eq!(
        described::<specs::crate_api::Run>(specs::crate_api::SPEC.id),
        ["run", "crate_api", "crate_api"]
    );
    assert_eq!(
        described::<specs::relative_api::Run>(specs::relative_api::SPEC.id),
        ["run", "relative_api", "relative_api"]
    );
}

#[tokio::test]
async fn a_spec_the_parent_module_sees_is_used_from_it() {
    outer::call().await;

    assert_eq!(
        outer::described(),
        [
            ["run", "super_api", "super_api"],
            ["run", "in_api", "in_api"]
        ]
    );
}
