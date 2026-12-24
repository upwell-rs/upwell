//! The module of a spec trait, through the test protocol's `#[test_spec]`: the marker of each
//! operation and the spec's descriptor, also across extended specs.

use std::convert::Infallible;

use upwell::spec::{Operation, Shape, SpecDescriptor};
use upwell_test_macros::test_spec;

/// A health spec, in a module so that it is reached by path and under another name.
mod health {
    use upwell_test_macros::test_spec;

    /// The health of a service.
    #[test_spec]
    pub trait HealthApi {
        async fn check(&self) -> bool;
    }
}

/// A spec that another one extends by its path.
mod audit {
    use upwell_test_macros::test_spec;

    /// The audit of a service.
    #[test_spec(ops = audit_ops)]
    pub trait AuditApi {
        async fn audit(&self);
    }
}

/// The types of the ledger, none of which has a serde impl or a derive.
mod types {
    /// A transaction to record.
    pub struct RecordTx;

    /// A recorded transaction.
    pub struct Recorded;

    /// The error of a ledger.
    pub struct LedgerError;

    /// A type that has the name of an operation's marker.
    pub struct Balance;
}

/// Specs whose `upwell` root is written relative to their module.
mod rooted {
    use ::upwell as renamed;
    use upwell_test_macros::test_spec;

    /// The facade, reached through a module.
    mod reexports {
        pub use ::upwell;
    }

    /// A spec whose root is a module beside it.
    #[allow(dead_code)]
    #[test_spec(upwell = reexports::upwell)]
    pub trait BareApi {
        async fn run(&self);
    }

    /// A spec whose root is an imported name.
    #[allow(dead_code)]
    #[test_spec(upwell = renamed)]
    pub trait ImportedApi {
        async fn run(&self);
    }

    /// A spec whose root starts with `self`.
    #[allow(dead_code)]
    #[test_spec(upwell = self::reexports::upwell)]
    pub trait SelfApi {
        async fn run(&self);
    }

    /// A module below the facade's.
    pub mod below {
        use upwell_test_macros::test_spec;

        /// A spec whose root starts with `super`.
        #[allow(dead_code)]
        #[test_spec(upwell = super::reexports::upwell)]
        pub trait SuperApi {
            async fn run(&self);
        }
    }

    /// A spec whose root is a crate named without `::`.
    #[allow(dead_code)]
    #[test_spec(upwell = upwell)]
    pub trait CrateApi {
        async fn run(&self);
    }
}

/// A spec whose root has the name of an operation's marker.
mod shadowed {
    use ::upwell as Upwell;
    use upwell_test_macros::test_spec;

    /// A spec with an operation named like its root.
    #[allow(dead_code)]
    #[test_spec(upwell = Upwell)]
    pub trait ShadowApi {
        async fn upwell(&self);
    }
}

/// A spec whose operations have markers named like items of the prelude.
mod prelude {
    use upwell_test_macros::test_spec;

    /// A spec with operations named `send`, `ok` and `some`, and one named like a derive.
    #[allow(dead_code)]
    #[test_spec]
    pub trait PostApi {
        async fn send(&self, letter: String) -> Option<String>;
        async fn ok(&self) -> Result<(), String>;
        async fn some(&self);
        async fn clone(&self);
    }
}

use health::HealthApi as Probe;
#[cfg(feature = "client")]
use health::HealthApiClient as ProbeClient;
use types::{Balance, LedgerError, RecordTx, Recorded};

/// A ledger spec with every kind of operation and two extended specs.
#[test_spec(
    id = "ledger",
    version = "2",
    name = "Ledger",
    extends(Probe, audit::AuditApi)
)]
#[allow(dead_code)]
trait LedgerApi: Probe + audit::AuditApi {
    /// Records a transaction.
    async fn record_tx(&self, tx: RecordTx) -> Result<Recorded, LedgerError>;

    async fn balance(&self, previous: Balance) -> Balance {
        previous
    }

    #[shape(ServerStreaming)]
    async fn watch(&self);

    #[shape(ClientStreaming)]
    async fn upload(&self);

    #[shape(Bidi)]
    async fn exchange(&self);

    #[shape(Message)]
    async fn notify(&self);

    #[cfg(any())]
    async fn never(&self, missing: Missing);

    fn local(&self) {}
}

/// A spec that extends the ledger through the paths `self` and `super` of a nested module.
mod nested {
    use upwell_test_macros::test_spec;

    /// A spec that names the spec it extends relative to its own module.
    #[test_spec(extends(super::health::HealthApi, self::Empty))]
    pub trait NestedApi: super::health::HealthApi + self::Empty {
        async fn run(&self);
    }

    /// A spec without operations.
    #[test_spec]
    pub trait Empty {}
}

/// The name, shape and types of `O`.
fn operation<O: Operation<Input = I, Output = R, Error = E>, I, R, E>() -> (&'static str, Shape) {
    (O::NAME, O::SHAPE)
}

fn ids(specs: &[&SpecDescriptor]) -> Vec<&'static str> {
    specs.iter().map(|spec| spec.id).collect()
}

#[test]
fn a_marker_has_the_name_shape_and_types_of_its_operation() {
    assert_eq!(
        operation::<ledger_api::RecordTx, (RecordTx,), Recorded, LedgerError>(),
        ("record_tx", Shape::Unary)
    );
    assert_eq!(
        operation::<ledger_api::Balance, (Balance,), Balance, Infallible>(),
        ("balance", Shape::Unary)
    );
    assert_eq!(ledger_api::RecordTx::PATH, "LedgerApi.record_tx");
}

#[test]
fn a_marker_named_like_a_prelude_item_does_not_shadow_it() {
    use prelude::post_api::{Clone as CloneOp, Ok as OkOp, Send as SendOp, Some as SomeOp};

    let paths = [
        SendOp::path_for(&1),
        OkOp::path_for(&1),
        SomeOp::path_for(&1),
        CloneOp::path_for(&1),
    ];

    assert_eq!(
        paths,
        [
            "PostApi.send",
            "PostApi.ok",
            "PostApi.some",
            "PostApi.clone"
        ]
        .map(|path| Some(Ok(path)))
    );
}

#[test]
fn a_marker_is_copy_and_debug() {
    let marker = ledger_api::Watch;
    let copy = marker;

    assert_eq!(format!("{marker:?} {copy:?}"), "Watch Watch");
}

#[test]
fn an_operation_names_its_spec() {
    assert_eq!(ledger_api::RecordTx::SPEC, &ledger_api::SPEC);
    assert_eq!(ledger_api::RecordTx::SPEC.name, "Ledger");
    assert_ne!(health::health_api::Check::SPEC, ledger_api::RecordTx::SPEC);
}

#[test]
fn every_shape_reaches_its_marker() {
    let shapes = [
        ledger_api::Watch::SHAPE,
        ledger_api::Upload::SHAPE,
        ledger_api::Exchange::SHAPE,
        ledger_api::Notify::SHAPE,
    ];

    assert_eq!(
        shapes,
        [
            Shape::ServerStreaming,
            Shape::ClientStreaming,
            Shape::Bidi,
            Shape::Message
        ]
    );
}

#[test]
fn the_descriptor_records_the_spec_and_its_operations() {
    let spec = &ledger_api::SPEC;
    let ops: Vec<_> = spec.ops.iter().map(|op| (op.name, op.shape)).collect();

    assert_eq!(spec.id, "ledger");
    assert_eq!(spec.version, "2");
    assert_eq!(spec.name, "Ledger");
    assert_eq!(spec.protocol, "test");
    assert_eq!(spec.crate_name, env!("CARGO_PKG_NAME"));
    assert_eq!(spec.crate_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(
        ops,
        [
            ("record_tx", Shape::Unary),
            ("balance", Shape::Unary),
            ("watch", Shape::ServerStreaming),
            ("upload", Shape::ClientStreaming),
            ("exchange", Shape::Bidi),
            ("notify", Shape::Message),
        ]
    );
    assert_eq!(ids(spec.extends), ["health_api", "audit_api"]);
}

#[test]
fn the_trait_constant_is_the_descriptor_of_the_module() {
    let of_trait = <Ledger as LedgerApi>::__UPWELL_SPEC;

    assert_eq!(of_trait, &ledger_api::SPEC);
    assert_eq!(ids(of_trait.extends), ids(ledger_api::SPEC.extends));
}

#[test]
fn defaults_and_the_ops_argument_name_the_descriptor() {
    let spec = &health::health_api::SPEC;

    assert_eq!(spec.id, "health_api");
    assert_eq!(spec.version, "1");
    assert_eq!(spec.name, "HealthApi");
    assert!(spec.extends.is_empty());
    assert_eq!(audit::audit_ops::SPEC.id, "audit_api");
    assert_eq!(audit::audit_ops::Audit::NAME, "audit");
}

#[test]
fn a_spec_is_extended_through_relative_paths() {
    assert_eq!(
        ids(nested::nested_api::SPEC.extends),
        ["health_api", "empty"]
    );
    assert!(nested::empty::SPEC.ops.is_empty());
}

#[test]
fn a_relative_upwell_root_reaches_the_module() {
    let ids = [
        rooted::bare_api::SPEC.id,
        rooted::imported_api::SPEC.id,
        rooted::self_api::SPEC.id,
        rooted::below::super_api::SPEC.id,
        rooted::crate_api::SPEC.id,
    ];

    assert_eq!(
        ids,
        [
            "bare_api",
            "imported_api",
            "self_api",
            "super_api",
            "crate_api"
        ]
    );
}

/// An implementation of the ledger and of the specs it extends.
struct Ledger;

impl Probe for Ledger {
    async fn check(&self) -> bool {
        true
    }
}

impl audit::AuditApi for Ledger {
    async fn audit(&self) {}
}

impl LedgerApi for Ledger {
    async fn record_tx(&self, _tx: RecordTx) -> Result<Recorded, LedgerError> {
        Ok(Recorded)
    }

    async fn watch(&self) {}

    async fn upload(&self) {}

    async fn exchange(&self) {}

    async fn notify(&self) {}
}

impl nested::Empty for Ledger {}

impl nested::NestedApi for Ledger {
    async fn run(&self) {}
}

#[tokio::test]
async fn an_implementation_answers_the_operations() {
    assert!(Probe::check(&Ledger).await);
    audit::AuditApi::audit(&Ledger).await;
    nested::NestedApi::run(&Ledger).await;
    LedgerApi::local(&Ledger);
}

#[test]
fn a_marker_named_like_the_root_leaves_the_descriptor_reachable() {
    assert_eq!(shadowed::shadow_api::SPEC.id, "shadow_api");
    assert_eq!(shadowed::shadow_api::Upwell::NAME, "upwell");
}

#[test]
fn a_root_imported_in_a_function_reaches_the_module() {
    use ::upwell as renamed;

    /// A spec whose root is a name of this function.
    #[allow(dead_code)]
    #[test_spec(upwell = renamed)]
    trait LocalBareApi {
        async fn run(&self);
    }

    assert_eq!(local_bare_api::SPEC.id, "local_bare_api");
}

#[test]
fn a_spec_declared_in_a_function_has_its_module() {
    /// A transaction that only this function can name.
    struct Local;

    /// A spec that is local to a function.
    #[allow(dead_code)]
    #[test_spec]
    trait LocalApi {
        async fn record(&self, tx: Local);
    }

    assert_eq!(local_api::Record::NAME, "record");
    assert_eq!(local_api::Record::PATH, "LocalApi.record");
    assert_eq!(local_api::SPEC.ops.len(), 1);
    assert_eq!(
        operation::<local_api::Record, (Local,), (), Infallible>(),
        ("record", Shape::Unary)
    );
}
