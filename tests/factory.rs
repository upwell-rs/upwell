//! Construction via the `Factory` machinery: `#[init]` constructors driven through
//! the build-time DI traits. Covers a sync constructor, an async fallible one, and
//! the newly-enabled non-`Arc` parameter shapes (`Cfg<T>`).

use std::sync::Arc;

use upwell::{AppError, Cfg, component, config, methods};
use upwell_test_utils::protocol::{TestApp as App, TestProtocolServer};
use upwell_test_utils::{deadline, ok};

#[config]
#[derive(serde::Deserialize)]
struct FactoryCfg {
    seed: u32,
}

/// A plain dependency built by a sync `#[init]`.
#[component]
struct Counter {
    #[default]
    base: u32,
}

/// Service constructed by an async, fallible `#[init]` taking both an injected
/// component (`Arc<Counter>`) and a config binding (`Cfg<FactoryCfg>`) — a parameter
/// shape the old `Arc<T>`-only `#[init]` could not express.
#[component]
struct FactorySvc {
    // Set by `#[init]`; `#[default]` so the field-injection default factory (which
    // the macro always emits) still type-checks. `default_factory = false` will
    // remove that requirement.
    #[default]
    total: u32,
}

#[methods]
impl FactorySvc {
    #[init]
    async fn create(counter: Arc<Counter>, cfg: Cfg<FactoryCfg>) -> Result<Self, AppError> {
        Ok(Self {
            total: counter.base + cfg.get().seed,
        })
    }
}

/// Built by an async, fallible `#[init]` returning
/// `Result<Self, Box<dyn Error + Send + Sync>>`, proving an app-defined boxed error
/// converts into `AppError` (via the catch-all `AppError::Other`) and satisfies the
/// factory's `E: Into<Error>` bound. The `?` on a `ParseIntError` exercises that path.
#[component]
struct BoxedErrComp {
    #[default]
    value: u32,
}

#[methods]
impl BoxedErrComp {
    #[init]
    async fn create(
        cfg: Cfg<FactoryCfg>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let parsed: u32 = "7".parse()?;

        Ok(Self {
            value: cfg.get().seed + parsed,
        })
    }
}

/// Built by an explicit async `factory = path` (not field injection); its `label`
/// field is a plain `String`, which compiles only because no default factory is
/// emitted when `factory = ..` is set.
#[component(factory = Tagged::make)]
struct Tagged {
    label: String,
}

impl Tagged {
    async fn make(counter: Arc<Counter>) -> Self {
        Self {
            label: format!("tagged-{}", counter.base),
        }
    }
}

/// A manual component: no factory is emitted, so it must be provided via
/// `with_component`. Its field is a plain `String` the framework never injects.
#[component(default_factory = false)]
struct Manual {
    note: String,
}

async fn start() -> TestProtocolServer {
    let config = upwell::ConfigManager::<upwell::config::Toml>::from_str("[factory]\nseed = 100\n")
        .expect("parse config");

    let app = App::builder("test")
        .auto_discover()
        .config::<FactoryCfg>("factory")
        .config_source(config)
        .with_component(Manual {
            note: "manual-note".to_string(),
        })
        .build()
        .await
        .expect("build app");

    TestProtocolServer::start(app).await
}

#[tokio::test]
async fn init_factory_resolves_component_and_config_params() {
    let server = start().await;
    let conn = server.connect().await;

    let value = deadline(
        "total call",
        conn.call(|svc: Arc<FactorySvc>| async move { ok(svc.total) }),
    )
    .await
    .expect("total call succeeds");

    // Counter.base defaults to 0; cfg.seed = 100 → total = 100.
    assert_eq!(value, 100);

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn explicit_factory_path_constructs() {
    let server = start().await;
    let conn = server.connect().await;

    let value = deadline(
        "label call",
        conn.call(|tagged: Arc<Tagged>| async move { ok(tagged.label.clone()) }),
    )
    .await
    .expect("label call succeeds");

    // Tagged::make ran with its injected Counter (base 0).
    assert_eq!(value, "tagged-0");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn manual_component_is_provided_not_built() {
    let server = start().await;
    let conn = server.connect().await;

    let value = deadline(
        "note call",
        conn.call(|manual: Arc<Manual>| async move { ok(manual.note.clone()) }),
    )
    .await
    .expect("note call succeeds");

    assert_eq!(value, "manual-note");

    server.shutdown([conn]).await;
}

#[tokio::test]
async fn boxed_error_init_constructs() {
    let server = start().await;
    let conn = server.connect().await;

    let value = deadline(
        "boxed call",
        conn.call(|comp: Arc<BoxedErrComp>| async move { ok(comp.value) }),
    )
    .await
    .expect("boxed call succeeds");

    // cfg.seed = 100, parsed = 7 → value = 107.
    assert_eq!(value, 107);

    server.shutdown([conn]).await;
}
