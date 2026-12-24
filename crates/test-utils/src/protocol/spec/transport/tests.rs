use std::convert::Infallible;

use upwell_client::ClientError;

use super::*;

async fn call(transport: &TestTransport) -> Result<u32, ClientError<Infallible>> {
    transport.unary("Ledger.record", 3_u32).await
}

#[tokio::test]
async fn a_call_keeps_its_request_and_takes_the_next_reply() {
    let transport = TestTransport::new();

    transport.reply(7_u32);

    let answered = call(&transport).await;
    let (path, request) = transport.take_sent().expect("the call was sent");

    assert_eq!(answered.expect("a reply is queued"), 7);
    assert_eq!(path, "Ledger.record");
    assert_eq!(request.take::<u32>(), Ok(3));
    assert!(transport.take_sent().is_none());
}

#[tokio::test]
async fn a_call_without_a_fitting_reply_fails() {
    let transport = TestTransport::new();
    let unanswered = call(&transport).await;

    transport.reply("seven");

    let mistyped = call(&transport).await;

    assert!(matches!(unanswered, Err(ClientError::ConnectionClosed)));
    assert!(matches!(mistyped, Err(ClientError::Decode(_))));
}

#[tokio::test]
async fn a_call_without_a_reply_keeps_its_request() {
    let transport = TestTransport::new();
    let unanswered = call(&transport).await;
    let (path, request) = transport.take_sent().expect("the call was sent");

    assert!(matches!(unanswered, Err(ClientError::ConnectionClosed)));
    assert_eq!(path, "Ledger.record");
    assert_eq!(request.take::<u32>(), Ok(3));
}

#[test]
fn a_ticket_that_holds_nothing_is_not_decoded() {
    let transport = TestTransport::new();
    let ticket = transport.encode(3_u32).expect("every value is encoded");
    let held: Result<u32, _> = transport.decode(ticket.clone());

    assert_eq!(held.expect("the value is held"), 3);

    for unknown in [ticket, Vec::new()] {
        let decoded: Result<u32, _> = transport.decode(unknown);
        let error = decoded.expect_err("no value is held");

        assert!(
            error
                .to_string()
                .contains("no value is held under this ticket")
        );
    }
}

#[test]
fn a_ticket_that_holds_nothing_is_not_exchanged() {
    let transport = TestTransport::new();

    transport.reply(7_u32);

    assert!(transport.exchange("Ledger.record", &[]).is_none());
    assert!(transport.take_sent().is_none());
    assert_eq!(transport.wire().replies.len(), 1);
}
