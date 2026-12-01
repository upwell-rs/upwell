#![allow(dead_code)]

//! DI-backed controller middleware runs only on its controller's routes, inside the request
//! seeder layer (#128): a component it reaches over a declared edge may require a request seed,
//! even when no handler injects it.

use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use upwell::axum::axum::extract::Request;
use upwell::axum::axum::http::StatusCode;
use upwell::axum::axum::http::request::Parts;
use upwell::axum::axum::middleware::Next;
use upwell::axum::axum::response::{IntoResponse, Response};
use upwell::axum::prelude::*;
use upwell::axum::{AxumMiddleware, RequestSeeder};
use upwell::context::Current;
use upwell::prelude::*;
use upwell_test_utils::{TestEnvironment, TestServer, deadline};

app! {
    /// Generated host for the controller-middleware reach test.
    app ControllerMiddlewareReachApplication {
        name: "controller-middleware-seed-reach",
        protocol: upwell::axum::Axum,
    }
}

/// Who a request runs as, seeded for controller routes only.
#[context(scopes = [HttpRequest])]
#[derive(Clone)]
struct Identity {
    subject: String,
}

/// Seeds the identity from the `x-user` header.
#[component]
struct HeaderIdentity;

impl RequestSeeder for HeaderIdentity {
    type Seed = Identity;

    async fn seed(&self, request: &Parts) -> Result<Identity, Response> {
        request
            .headers
            .get("x-user")
            .and_then(|value| value.to_str().ok())
            .map(|subject| Identity {
                subject: subject.to_owned(),
            })
            .ok_or_else(|| StatusCode::UNAUTHORIZED.into_response())
    }
}

/// The request's audit log, which needs its identity.
#[component(scope = HttpRequest)]
struct AuditLog {
    identity: Identity,
}

/// Controller middleware reading the request's audit log.
#[component]
struct AuditMiddleware {
    audit: Current<Arc<AuditLog>>,
}

impl AxumMiddleware for AuditMiddleware {
    async fn handle(&self, request: Request, next: Next) -> Response {
        let Ok(audit) = self.audit.get().await else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        let mut response = next.run(request).await;
        let subject = audit.identity.subject.parse().expect("a header value");

        response.headers_mut().insert("x-audited", subject);

        response
    }
}

/// A controller whose middleware reads the audit log; its handler injects nothing.
#[controller(path = "/audit", middleware = [AuditMiddleware])]
struct AuditController {}

#[handlers]
impl AuditController {
    #[get("/")]
    async fn audit(&self) -> &'static str {
        "audited"
    }
}

/// The status line and headers of a raw `GET path` with `headers`.
async fn get(address: std::net::SocketAddr, path: &str, headers: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(address)
        .await
        .expect("the server accepts");
    let request =
        format!("GET {path} HTTP/1.1\r\nhost: test\r\n{headers}connection: close\r\n\r\n");
    let mut response = String::new();

    stream
        .write_all(request.as_bytes())
        .await
        .expect("the request is sent");
    stream
        .read_to_string(&mut response)
        .await
        .expect("the response is read");

    response
        .split_once("\r\n\r\n")
        .map_or(response.as_str(), |(head, _)| head)
        .to_owned()
}

#[tokio::test]
async fn a_component_controller_middleware_reaches_may_require_a_request_seed() {
    let environment = TestEnvironment::new("upwell-http-controller-middleware-seed-reach-");
    let app = ControllerMiddlewareReachApplication::builder()
        .expect("app builder")
        .config_source(environment.config())
        .directories(environment.directories())
        .request_seed::<Identity, HeaderIdentity>()
        .build()
        .await
        .expect("controller middleware runs only where the identity is seeded");
    let server = TestServer::start_with_guard(app, environment).await;
    let head = deadline(
        "an audited request",
        get(server.address(), "/audit", "x-user: alice\r\n"),
    )
    .await;

    assert!(head.contains("200"), "{head}");
    assert!(head.contains("x-audited: alice"), "{head}");

    server.shutdown().await;
}

#[tokio::test]
async fn controller_routes_must_seed_what_controller_middleware_requires() {
    let environment = TestEnvironment::new("upwell-http-controller-middleware-seed-reach-");

    let Err(error) = ControllerMiddlewareReachApplication::builder()
        .expect("app builder")
        .config_source(environment.config())
        .directories(environment.directories())
        .build()
        .await
    else {
        panic!("no seeder fills the identity the controller middleware's audit log needs");
    };
    let message = error.to_string();

    assert!(message.contains("AuditLog"), "{message}");
    assert!(message.contains("axum controller routes"), "{message}");
}
