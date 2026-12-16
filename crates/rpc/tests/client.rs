//! End-to-end tests for the generated client SDK, driven over a real byte pipe
//! (`tokio::io::duplex`) so the codec, `CallId` multiplexing, and stream
//! termination are all exercised — the parts the in-memory transport bypasses.
//!
//! A single service is served on one duplex connection; the generated
//! `CalcClient<C>` — generic over the protocol transport `C`, with one method per
//! `#[rpc]` in a capability-bounded impl block — drives it. The assertions double
//! as the codegen smoke test: they pin the return-type extraction rules
//! (`Result<T, E>` decoding to `T` with the error typed as `E::Body`, `Option<T>`
//! left intact, and each streaming kind).

#![cfg(feature = "client")]

mod common;

use serde::{Deserialize, Serialize};
use tokio::io::{DuplexStream, ReadHalf, WriteHalf};

use futures::StreamExt;
use upwell::client::ClientError;
use upwell_rpc::transport::{PeerInfo, StreamConnection, Transport};
use upwell_rpc::{
    App, ErrorResponse, Payload, ResponseError, ResponseStream, StreamClientTransport, Streaming,
    handlers, service,
};

use common::{AbortOnDropTask, deadline};

// ---------------------------------------------------------------------------
// A service covering every return shape the client codegen must handle.
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct AddRequest {
    a: i32,
    b: i32,
}

/// The structured body a `CalcError` serializes — deliberately a different type
/// from the error itself, to prove the client recovers `E::Body`, not `E`.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct CalcErrorBody {
    reason: String,
}

/// A handler error whose serialized body is a distinct type.
#[derive(Debug)]
enum CalcError {
    Negative,
}

impl ResponseError for CalcError {
    type Body = CalcErrorBody;

    fn error_response(self) -> ErrorResponse {
        let body = CalcErrorBody {
            reason: "operands must be non-negative".to_string(),
        };

        ErrorResponse::with_serialized_body(self.status_code(), &body)
    }
}

/// Stateless calculator service, exercising every return shape the client codegen handles.
#[service(id = "calc", version = "0.1")]
struct Calc;

#[handlers]
impl Calc {
    #[rpc]
    async fn ping() -> u32 {
        1
    }

    #[rpc]
    async fn add(Payload(req): Payload<AddRequest>) -> Result<i32, CalcError> {
        if req.a < 0 || req.b < 0 {
            return Err(CalcError::Negative);
        }

        Ok(req.a + req.b)
    }

    #[rpc]
    async fn maybe(Payload(present): Payload<bool>) -> Option<u32> {
        present.then_some(7)
    }

    #[rpc]
    async fn count(Payload(n): Payload<u32>) -> ResponseStream<u32> {
        ResponseStream::new(futures::stream::iter((0..n).map(Ok)))
    }

    #[rpc]
    async fn fail_before_stream() -> Result<ResponseStream<u32>, CalcError> {
        Err(CalcError::Negative)
    }

    #[rpc]
    async fn sum(mut input: Streaming<u32>) -> upwell_rpc::Result<u32> {
        let mut total = 0;

        while let Some(item) = input.next().await {
            total += item?;
        }

        Ok(total)
    }

    #[rpc]
    async fn echo(input: Streaming<u32>) -> ResponseStream<u32> {
        ResponseStream::new(input.map(|item| item.map(|v| v * 2)))
    }
}

// ---------------------------------------------------------------------------
// Harness: serve one duplex connection, return a client over the other half.
// ---------------------------------------------------------------------------

type ServerConn = StreamConnection<ReadHalf<DuplexStream>, WriteHalf<DuplexStream>>;
type Client = CalcClient<StreamClientTransport<WriteHalf<DuplexStream>>>;

/// Owns the generated client and its checked daemon task.
struct TestClient {
    client: Option<Client>,
    shutdown: upwell::ShutdownHandle,
    task: AbortOnDropTask<upwell_rpc::Result<()>>,
}

impl TestClient {
    fn client(&self) -> &Client {
        self.client.as_ref().expect("test client is present")
    }

    async fn shutdown(mut self) {
        self.shutdown.shutdown();
        drop(self.client.take());

        self.task
            .join()
            .await
            .expect("duplex daemon stops without error");
    }
}

/// A transport that yields exactly one pre-built connection, then never again.
struct OnceTransport {
    conn: Option<ServerConn>,
}

impl Transport for OnceTransport {
    type Connection = ServerConn;

    async fn accept(&mut self) -> upwell_rpc::transport::Result<Self::Connection> {
        match self.conn.take() {
            Some(conn) => Ok(conn),

            None => std::future::pending().await,
        }
    }
}

/// Builds the daemon, serves it over one half of a duplex pipe, and wraps the
/// other half in a generated client.
async fn start() -> TestClient {
    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let (server_read, server_write) = tokio::io::split(server_io);
    let (client_read, client_write) = tokio::io::split(client_io);

    let daemon = App::builder("test")
        .auto_discover()
        .build()
        .await
        .expect("build daemon");
    let shutdown = daemon.shutdown_handle();
    let server_conn = StreamConnection::new(server_read, server_write, PeerInfo { addr: None });
    let task = AbortOnDropTask::spawn(
        "duplex daemon",
        daemon.serve(OnceTransport {
            conn: Some(server_conn),
        }),
    );
    let client = CalcClient::new(StreamClientTransport::new(client_read, client_write));

    TestClient {
        client: Some(client),
        shutdown,
        task,
    }
}

// ---------------------------------------------------------------------------
// Unary
// ---------------------------------------------------------------------------

#[tokio::test]
async fn unary_bare_value() {
    let server = start().await;

    assert_eq!(
        deadline("Calc.ping call", server.client().ping())
            .await
            .expect("ping"),
        1
    );

    server.shutdown().await;
}

#[tokio::test]
async fn unary_result_ok() {
    let server = start().await;

    let sum = deadline(
        "Calc.add call",
        server.client().add(AddRequest { a: 2, b: 3 }),
    )
    .await
    .expect("add");

    assert_eq!(sum, 5);

    server.shutdown().await;
}

#[tokio::test]
async fn unary_result_err_decodes_body_type() {
    let server = start().await;

    // `add` returns `Result<i32, CalcError>`, but the wire body is a
    // `CalcErrorBody`; the generated client types the error as `E::Body`, so the
    // raw bytes decode to the structured body. (Decoding the error body is the
    // caller's job — the framework's client makes no serialization assumption.)
    match deadline(
        "failing Calc.add call",
        server.client().add(AddRequest { a: -1, b: 3 }),
    )
    .await
    {
        Err(ClientError::Remote(err)) => {
            let body: CalcErrorBody = postcard::from_bytes(err.raw()).expect("decode body");

            assert_eq!(
                body,
                CalcErrorBody {
                    reason: "operands must be non-negative".to_string(),
                }
            );
        }

        other => panic!("expected remote error, got {other:?}"),
    }

    server.shutdown().await;
}

#[tokio::test]
async fn unary_option_is_not_peeled() {
    let server = start().await;

    assert_eq!(
        deadline("present Calc.maybe call", server.client().maybe(true))
            .await
            .expect("maybe"),
        Some(7)
    );
    assert_eq!(
        deadline("absent Calc.maybe call", server.client().maybe(false))
            .await
            .expect("maybe"),
        None
    );

    server.shutdown().await;
}

// ---------------------------------------------------------------------------
// Streaming
// ---------------------------------------------------------------------------

#[tokio::test]
async fn server_stream_collects_items() {
    let server = start().await;

    let mut stream = deadline("Calc.count call", server.client().count(4u32))
        .await
        .expect("count");
    let mut items = Vec::new();

    while let Some(item) = deadline("Calc.count receive", stream.next()).await {
        items.push(item.expect("item"));
    }

    assert_eq!(items, vec![0, 1, 2, 3]);

    server.shutdown().await;
}

#[tokio::test]
async fn server_stream_pre_stream_error_preserves_remote_body() {
    let server = start().await;

    let mut stream = deadline(
        "Calc.fail_before_stream call",
        server.client().fail_before_stream(),
    )
    .await
    .expect("stream handle");

    match deadline("Calc.fail_before_stream receive", stream.next()).await {
        Some(Err(ClientError::Remote(err))) => {
            let body: CalcErrorBody = postcard::from_bytes(err.raw()).expect("decode body");

            assert_eq!(
                body,
                CalcErrorBody {
                    reason: "operands must be non-negative".to_string(),
                }
            );
        }

        other => panic!("expected remote stream error, got {other:?}"),
    }

    assert!(
        deadline("Calc.fail_before_stream end", stream.next())
            .await
            .is_none()
    );

    server.shutdown().await;
}

#[tokio::test]
async fn client_stream_sums_inputs() {
    let server = start().await;

    // Client-streaming: hand the input stream, the single response comes straight
    // back, mirroring the daemon's `(stream) -> value` shape.
    let total = deadline(
        "Calc.sum call",
        server.client().sum(futures::stream::iter([1u32, 2, 3, 4])),
    )
    .await
    .expect("sum");

    assert_eq!(total, 10);

    server.shutdown().await;
}

#[tokio::test]
async fn bidi_echoes_doubled() {
    let server = start().await;

    // Symmetric bidi: hand it the input stream, read the response stream back.
    let mut replies = deadline(
        "Calc.echo call",
        server.client().echo(futures::stream::iter([5u32, 7])),
    )
    .await
    .expect("echo");

    assert_eq!(
        deadline("first Calc.echo receive", replies.next())
            .await
            .expect("item")
            .expect("ok"),
        10
    );
    assert_eq!(
        deadline("second Calc.echo receive", replies.next())
            .await
            .expect("item")
            .expect("ok"),
        14
    );
    assert!(deadline("Calc.echo end", replies.next()).await.is_none());

    server.shutdown().await;
}

#[tokio::test]
async fn bidi_channel_input_is_concurrent() {
    let server = start().await;

    // The input stream is a channel the caller pushes into — their "sink". Sending
    // and receiving are independent, so the caller can drive cause-and-effect
    // themselves: push one item, then read its reply, then push the next.
    let (tx, rx) = tokio::sync::mpsc::channel::<u32>(8);
    let input = futures::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    let mut replies = deadline("channel Calc.echo call", server.client().echo(input))
        .await
        .expect("echo");

    deadline("first channel input send", tx.send(3))
        .await
        .expect("send first input");
    assert_eq!(
        deadline("first channel Calc.echo receive", replies.next())
            .await
            .expect("item")
            .expect("ok"),
        6
    );

    deadline("second channel input send", tx.send(10))
        .await
        .expect("send second input");
    assert_eq!(
        deadline("second channel Calc.echo receive", replies.next())
            .await
            .expect("item")
            .expect("ok"),
        20
    );

    drop(tx);
    assert!(
        deadline("channel Calc.echo end", replies.next())
            .await
            .is_none()
    );

    server.shutdown().await;
}

// ---------------------------------------------------------------------------
// Concurrency: two calls multiplexed over one connection
// ---------------------------------------------------------------------------

#[tokio::test]
async fn concurrent_calls_multiplex() {
    let server = start().await;

    let (a, b) = deadline("concurrent Calc.add calls", async {
        tokio::join!(
            server.client().add(AddRequest { a: 1, b: 1 }),
            server.client().add(AddRequest { a: 10, b: 10 }),
        )
    })
    .await;

    assert_eq!(a.expect("a"), 2);
    assert_eq!(b.expect("b"), 20);

    server.shutdown().await;
}
