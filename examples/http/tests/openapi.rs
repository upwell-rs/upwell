//! End-to-end OpenAPI generation: the `#[dto]`/`#[handlers]` macros lower schemas and operations
//! into the link-time slices, and `build_openapi` folds them into a document. These tests link the
//! example's controllers (so the slices are populated) and assert the resulting spec.

#![cfg(not(target_family = "wasm"))]

// Anchor the example library so the classic (macOS) linker actually processes its object files, and
// with them the `#[linkme]` OpenAPI/controller registrations the greeter contributes. A plain path
// reference can be dropped as dead code; `extern crate` forces the crate to be linked in.
extern crate upwell_example_http;

use upwell_axum::build_openapi;
use upwell_axum::utoipa;

/// Builds the document once with the example's controllers linked in.
fn doc() -> utoipa::openapi::OpenApi {
    build_openapi("HTTP Example", "1.0.0", "")
}

#[test]
fn greet_controller_routes_are_documented() {
    let doc = doc();
    let paths = &doc.paths.paths;

    // Base joined with each route's relative path.
    let greet_who = paths
        .get("/greet/{who}")
        .expect("GET /greet/{who} is documented");

    assert!(greet_who.get.is_some(), "the {{who}} route is a GET");

    let greet_root = paths.get("/greet").expect("/greet is documented");

    assert!(greet_root.get.is_some(), "GET /greet exists");
    assert!(greet_root.post.is_some(), "POST /greet exists");

    assert!(
        paths.contains_key("/greet/{who}/ticket"),
        "the ticketed route is documented"
    );
}

#[test]
fn inferred_redirect_and_declared_error_responses_are_documented() {
    let doc = doc();
    let login = doc.paths.paths["/me/login"]
        .get
        .as_ref()
        .expect("GET /me/login");
    let callback = doc.paths.paths["/me/login/callback"]
        .get
        .as_ref()
        .expect("GET /me/login/callback");

    assert!(login.responses.responses.contains_key("303"));
    assert!(callback.responses.responses.contains_key("403"));
    assert!(!callback.responses.responses.contains_key("200"));

    let utoipa::openapi::RefOr::T(forbidden) = &callback.responses.responses["403"] else {
        panic!("403 response should be inline")
    };

    assert!(forbidden.content.contains_key("application/json"));
}

#[test]
fn response_contract_examples_document_only_real_statuses() {
    let doc = doc();
    let generated = doc.paths.paths["/responses/generated/{accepted}"]
        .get
        .as_ref()
        .expect("generated response route");
    let manual = doc.paths.paths["/responses/manual/{accepted}"]
        .get
        .as_ref()
        .expect("manual response route");
    let authoritative = doc.paths.paths["/responses/authoritative"]
        .get
        .as_ref()
        .expect("authoritative response route");
    let empty = doc.paths.paths["/responses/empty"]
        .delete
        .as_ref()
        .expect("empty response route");

    assert_eq!(
        generated.responses.responses.keys().collect::<Vec<_>>(),
        ["202", "422"]
    );
    assert_eq!(
        manual.responses.responses.keys().collect::<Vec<_>>(),
        ["202", "422"]
    );
    assert_eq!(
        authoritative.responses.responses.keys().collect::<Vec<_>>(),
        ["418"]
    );
    assert_eq!(
        empty.responses.responses.keys().collect::<Vec<_>>(),
        ["204"]
    );

    for operation in [generated, manual] {
        for status in ["202", "422"] {
            let utoipa::openapi::RefOr::T(response) = &operation.responses.responses[status] else {
                panic!("{status} response should be inline")
            };

            assert!(response.content.contains_key("application/json"));
        }
    }
}

#[test]
fn path_parameter_is_typed_and_present() {
    let doc = doc();
    let op = doc.paths.paths["/greet/{who}"]
        .get
        .as_ref()
        .expect("GET /greet/{who}");
    let params = op.parameters.as_ref().expect("the route has a path param");

    assert!(
        params.iter().any(|p| p.name == "who"),
        "the `who` path parameter is documented, got {:?}",
        params.iter().map(|p| &p.name).collect::<Vec<_>>()
    );
}

#[test]
fn response_and_request_bodies_reference_dto_schemas() {
    let doc = doc();
    let components = doc.components.expect("components are present");

    // Every `#[dto]` used by the controller is a registered component schema.
    assert!(
        components.schemas.contains_key("GreetResponse"),
        "GreetResponse schema is registered, got {:?}",
        components.schemas.keys().collect::<Vec<_>>()
    );
    assert!(
        components.schemas.contains_key("TicketResponse"),
        "TicketResponse schema is registered"
    );
}

#[test]
fn base_path_becomes_a_server_entry() {
    let doc = build_openapi("HTTP Example", "1.0.0", "/api");
    let servers = doc.servers.expect("a base path yields a server entry");

    assert_eq!(servers[0].url, "/api");
}

// An OpenAPI fixture controller defined **in the test binary**, not the example library — so the
// example app never links or serves it. It exercises two spec behaviours the plain greeter does not:
// a `Form` body (documented as `application/x-www-form-urlencoded`) and a handler that overrides the
// generated responses via `#[openapi(responses(..))]`.
mod fixture {
    use upwell_axum::axum::extract::Form;
    use upwell_axum::dto;
    use upwell_axum::prelude::*;

    /// A form-encoded login submission.
    #[dto]
    pub struct LoginForm {
        pub user: String,
        pub password: String,
    }

    /// The login acknowledgement body.
    #[dto]
    pub struct LoginAck {
        pub user: String,
        pub ok: bool,
    }

    /// Documents OpenAPI-specific request/response shapes. Fieldless — it needs no state to feed the
    /// spec slices.
    #[controller(path = "/docs-demo")]
    pub struct DocsController;

    #[handlers]
    impl DocsController {
        /// `POST /docs-demo/login` — a form body, documented as `application/x-www-form-urlencoded`.
        #[post("/login")]
        async fn login(&self, Form(form): Form<LoginForm>) -> Json<LoginAck> {
            Json(LoginAck {
                user: form.user,
                ok: !form.password.is_empty(),
            })
        }

        /// `GET /docs-demo/teapot` — overrides the generated responses; the generated default `200`
        /// is dropped, so `utoipa::path` sees exactly one `responses` argument.
        #[get("/teapot")]
        #[openapi(responses(
            (status = 200, body = LoginAck, description = "brewed"),
            (status = 418, description = "I'm a teapot"),
        ))]
        async fn teapot(&self) -> Json<LoginAck> {
            Json(LoginAck {
                user: String::from("teapot"),
                ok: false,
            })
        }

        /// `GET /docs-demo/raw` — returns a raw axum `Response` (opaque, no schema).
        #[get("/raw")]
        async fn raw(&self) -> upwell_axum::axum::response::Response {
            use upwell_axum::axum::response::IntoResponse;

            "raw".into_response()
        }

        /// `GET /docs-demo/opaque` — the canonical `-> impl IntoResponse` axum handler (opaque, no
        /// schema). Must be a valid handler, documented bodyless, not schema-ified.
        #[get("/opaque")]
        async fn opaque(&self) -> impl upwell_axum::axum::response::IntoResponse {
            "opaque"
        }
    }
}

/// Builds the document with the in-test fixture controller linked in. The fixture lives in this test
/// binary, so its `#[linkme]` registrations are always part of the link — no anchor needed.
fn docs_doc() -> utoipa::openapi::OpenApi {
    build_openapi("HTTP Example", "1.0.0", "")
}

#[test]
fn form_request_body_is_documented_as_url_encoded() {
    let doc = docs_doc();
    let op = doc.paths.paths["/docs-demo/login"]
        .post
        .as_ref()
        .expect("POST /docs-demo/login is documented");
    let body = op.request_body.as_ref().expect("the form route has a body");

    // The `Form<T>` body must advertise the form media type, not utoipa's JSON default.
    assert!(
        body.content
            .contains_key("application/x-www-form-urlencoded"),
        "form body documents the urlencoded media type, got {:?}",
        body.content.keys().collect::<Vec<_>>()
    );
    assert!(
        !body.content.contains_key("application/json"),
        "form body must not be documented as JSON"
    );
}

#[test]
fn custom_responses_replace_the_generated_default() {
    let doc = docs_doc();
    let op = doc.paths.paths["/docs-demo/teapot"]
        .get
        .as_ref()
        .expect("GET /docs-demo/teapot is documented");

    // The custom `#[openapi(responses(..))]` set is present (that this even builds proves the
    // generated default was dropped rather than emitted as a second `responses` argument).
    assert!(
        op.responses.responses.contains_key("418"),
        "the custom 418 response is documented, got {:?}",
        op.responses.responses.keys().collect::<Vec<_>>()
    );
    assert!(
        op.responses.responses.contains_key("200"),
        "the custom 200 response is documented"
    );
}

#[test]
fn opaque_returns_are_documented_bodyless_not_schema_ified() {
    let doc = docs_doc();

    // A raw `Response` and an `impl IntoResponse` with no inferable leaves remain explicit default
    // responses. Inventing 200 would misdocument a handler whose hidden implementation may only
    // return errors or redirects.
    for path in ["/docs-demo/raw", "/docs-demo/opaque"] {
        let op = doc.paths.paths[path]
            .get
            .as_ref()
            .unwrap_or_else(|| panic!("GET {path} is documented"));
        let opaque = op
            .responses
            .responses
            .get("default")
            .unwrap_or_else(|| panic!("{path} has a default response"));

        let utoipa::openapi::RefOr::T(response) = opaque else {
            panic!("{path} default response is inline");
        };

        assert!(
            response.content.is_empty(),
            "{path} must be documented bodyless (no schema), got content: {:?}",
            response.content.keys().collect::<Vec<_>>()
        );
    }
}
