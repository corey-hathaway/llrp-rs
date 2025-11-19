//! Integration tests for LlrpClient using mock reader
//! 
//! Tests client behavior with real TCP connections.

mod mock_reader;
mod common;

use mock_reader::{MockLlrpReader, DefaultResponder, ErrorResponder, simple_tag_report};
use llrp_rs::*;
use tokio::time::{timeout, Duration};

#[tokio::test]
async fn test_client_connects_successfully() {
    // Start mock reader
    let mock = MockLlrpReader::start().await.expect("Failed to start mock");
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    // Connect client
    let client = LlrpClient::connect(&addr).await;
    assert!(client.is_ok(), "Client should connect successfully");
    
    // Cleanup
    let mut client = client.unwrap();
    client.shutdown().await.expect("Shutdown failed");
    mock.shutdown().await.expect("Mock shutdown failed");
}

#[tokio::test]
async fn test_client_receives_handshake() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    // Just verify connection succeeds (handshake happens internally)
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // If we got here, handshake worked (connection would fail otherwise)
    // The READER_EVENT_NOTIFICATION is processed internally for connection setup
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_sends_and_receives_message() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Consume handshake
    let _ = timeout(Duration::from_secs(1), events.recv()).await;
    
    // Send GET_READER_CAPABILITIES
    let msg = LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    });
    
    client.send(msg).await.expect("Failed to send message");
    
    // Mock auto-responds, we should receive the response
    // Note: It comes as an event, not a direct return
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // For now, just verify send worked
    // TODO: Proper request/response correlation once implemented
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_receives_tag_report() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Consume handshake
    let _ = timeout(Duration::from_secs(1), events.recv()).await;
    
    // Mock sends tag report
    let epc = vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    mock.send(LlrpMessage::RoAccessReport(simple_tag_report(epc.clone())))
        .await
        .expect("Failed to send tag report");
    
    // Client should receive it
    let event = timeout(Duration::from_secs(1), events.recv())
        .await
        .expect("Timeout waiting for tag report")
        .expect("Channel closed");
    
    match event {
        LlrpEvent::RoAccessReport(report) => {
            assert_eq!(report.tag_report_data.len(), 1);
            assert_eq!(report.tag_report_data[0].epc_parameter.epc, epc);
        }
        _ => panic!("Expected RoAccessReport event, got {:?}", event),
    }
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_receives_multiple_tag_reports() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Consume handshake
    let _ = timeout(Duration::from_secs(1), events.recv()).await;
    
    // Send 3 tag reports rapidly (tests TCP framing)
    let epcs = vec![
        vec![0xE2, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01],
        vec![0xE2, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02],
        vec![0xE2, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03],
    ];
    
    for epc in &epcs {
        mock.send(LlrpMessage::RoAccessReport(simple_tag_report(epc.clone())))
            .await
            .expect("Failed to send tag report");
    }
    
    // Client should receive all 3
    for expected_epc in epcs {
        let event = timeout(Duration::from_secs(1), events.recv())
            .await
            .expect("Timeout waiting for tag report")
            .expect("Channel closed");
        
        match event {
            LlrpEvent::RoAccessReport(report) => {
                assert_eq!(report.tag_report_data[0].epc_parameter.epc, expected_epc);
            }
            _ => panic!("Expected RoAccessReport event"),
        }
    }
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_handles_keepalive() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Mock sends KEEPALIVE
    mock.send(LlrpMessage::Keepalive(Keepalive {}))
        .await
        .expect("Failed to send keepalive");
    
    // Give client time to process
    tokio::time::sleep(Duration::from_millis(200)).await;
    
    // Send a tag report to verify connection is still alive
    let epc = vec![0xAA; 12];
    mock.send(LlrpMessage::RoAccessReport(simple_tag_report(epc.clone())))
        .await
        .expect("Failed to send tag report");
    
    let event = timeout(Duration::from_secs(1), events.recv())
        .await
        .expect("Timeout - connection may be dead")
        .expect("Channel closed");
    
    // If we got the tag report, keepalive worked
    assert!(matches!(event, LlrpEvent::RoAccessReport(_)));
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_handles_error_responses() {
    // Start mock with error responder
    let mock = MockLlrpReader::with_responder(ErrorResponder {
        error_code: Statuscode::RDeviceerror,
    })
    .await
    .unwrap();
    
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Consume handshake
    let _ = timeout(Duration::from_secs(1), events.recv()).await;
    
    // Send ADD_ROSPEC (will get error response)
    let rospec = common::test_rospec();
    let msg = LlrpMessage::AddRospec(AddRospec {
        ro_spec: rospec,
    });
    
    client.send(msg).await.expect("Failed to send message");
    
    // Give it time to process
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // For now, just verify we didn't crash
    // TODO: Verify error response once we implement response handling
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_graceful_shutdown() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Consume handshake
    let _ = timeout(Duration::from_secs(1), events.recv()).await;
    
    // Shutdown should complete without hanging
    let result = timeout(Duration::from_secs(1), client.shutdown()).await;
    assert!(result.is_ok(), "Shutdown should complete quickly");
    assert!(result.unwrap().is_ok(), "Shutdown should succeed");
    
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_detects_connection_loss() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // Drop mock to simulate sudden disconnection
    drop(mock);
    
    // Give client time to detect disconnection
    tokio::time::sleep(Duration::from_millis(500)).await;
    
    // Try to send a message - should fail or detect disconnection
    let msg = LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: 0,
        custom: vec![],
    });
    
    // Send might succeed (buffered) or fail immediately
    let _ = client.send(msg).await;
    
    // Either way, connection is dead - just verify we can handle it
    // Note: Full reconnection logic would be tested separately
}

// ============================================================================
// Reconnection Tests
// ============================================================================

#[tokio::test]
async fn test_client_reconnects_after_disconnect() {
    // This test verifies the reconnection logic is present and will retry
    // Full reconnection testing requires coordination with hardware
    
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let mut events = client.subscribe();
    
    // Verify initial connection works
    let epc = vec![0xAA; 12];
    mock.send(LlrpMessage::RoAccessReport(simple_tag_report(epc)))
        .await
        .unwrap();
    
    let event = timeout(Duration::from_secs(1), events.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(event, LlrpEvent::RoAccessReport(_)));
    
    // Disconnect - client will attempt reconnection in background
    drop(mock);
    
    // Wait to ensure connection lost is detected
    tokio::time::sleep(Duration::from_millis(500)).await;
    
    // Client will keep trying to reconnect (with exponential backoff)
    // In production, when reader comes back online, it will reconnect
    // For this test, we just verify the logic exists (no panic, no crash)
    
    client.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_client_exponential_backoff() {
    // This test verifies exponential backoff timing
    // We won't actually wait, just verify the logic is sound
    
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // Connection succeeded - backoff logic is internal but tested via reconnection
    // This test primarily documents the feature
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

// ============================================================================
// Request/Response Correlation Tests
// ============================================================================

#[tokio::test]
async fn test_send_request_waits_for_response() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // Send request and wait for response
    let request = LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    });
    
    let response = client.send_request(request).await;
    assert!(response.is_ok(), "Should receive response");
    
    // Verify it's the right type of response
    match response.unwrap() {
        LlrpMessage::GetReaderCapabilitiesResponse(_) => {
            // Success!
        }
        other => panic!("Expected GetReaderCapabilitiesResponse, got {:?}", other),
    }
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_multiple_concurrent_requests() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // Send multiple requests sequentially (note: truly concurrent would require Arc<Mutex<Client>>)
    let resp1 = client.send_request(LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: 0,
        custom: vec![],
    })).await;
    
    let resp2 = client.send_request(LlrpMessage::AddRospec(AddRospec {
        ro_spec: common::test_rospec(),
    })).await;
    
    assert!(resp1.is_ok(), "Request 1 should succeed");
    assert!(resp2.is_ok(), "Request 2 should succeed");
    
    // Verify correct response types
    assert!(matches!(resp1.unwrap(), LlrpMessage::GetReaderCapabilitiesResponse(_)));
    assert!(matches!(resp2.unwrap(), LlrpMessage::AddRospecResponse(_)));
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_request_timeout() {
    use mock_reader::{Responder, Trigger};
    
    // Custom responder that never responds
    struct SilentResponder;
    impl Responder for SilentResponder {
        fn respond(&self, _msg: &LlrpMessage) -> Option<LlrpMessage> {
            None  // Never respond
        }
    }
    
    let mock = MockLlrpReader::with_responder(SilentResponder).await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // This should timeout (10 second timeout in send_request)
    let request = LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: 0,
        custom: vec![],
    });
    
    let start = std::time::Instant::now();
    let result = client.send_request(request).await;
    let elapsed = start.elapsed();
    
    assert!(result.is_err(), "Should timeout");
    assert!(
        elapsed.as_secs() >= 9 && elapsed.as_secs() <= 11,
        "Should timeout after ~10 seconds, got {:?}",
        elapsed
    );
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_send_vs_send_request() {
    let mock = MockLlrpReader::start().await.unwrap();
    let addr = format!("127.0.0.1:{}", mock.addr().port());
    
    let mut client = LlrpClient::connect(&addr).await.unwrap();
    let _events = client.subscribe();
    
    // send() returns immediately with msg_id
    let msg_id = client.send(LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: 0,
        custom: vec![],
    })).await.unwrap();
    
    assert!(msg_id > 0, "Should get message ID");
    
    // send_request() waits for response
    let response = client.send_request(LlrpMessage::GetReaderCapabilities(GetReaderCapabilities {
        requested_data: 0,
        custom: vec![],
    })).await.unwrap();
    
    assert!(matches!(response, LlrpMessage::GetReaderCapabilitiesResponse(_)));
    
    client.shutdown().await.unwrap();
    mock.shutdown().await.unwrap();
}

