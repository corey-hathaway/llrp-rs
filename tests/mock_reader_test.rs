//! Tests for the mock reader itself
//! 
//! Validates that the mock reader infrastructure works correctly.

mod mock_reader;

use mock_reader::{MockLlrpReader, DefaultResponder, ErrorResponder};
use llrp_rs::*;
use tokio::time::{timeout, Duration};

#[tokio::test]
async fn test_mock_reader_starts_and_stops() {
    // Phase 1 validation: Can we start and stop the mock?
    let mock = MockLlrpReader::start().await.expect("Failed to start mock reader");
    
    // Get address (proves it's listening)
    let addr = mock.addr();
    assert_ne!(addr.port(), 0, "Mock should bind to non-zero port");
    
    // Note: Mock reader waits for a connection before processing shutdown
    // Just drop it to test cleanup works
    drop(mock);
    
    // If we got here without hanging, the test passes
}

#[tokio::test]
async fn test_mock_reader_accepts_connection() {
    // Phase 1 validation: Can a client connect?
    let mock = MockLlrpReader::start().await.expect("Failed to start mock reader");
    
    // Try to connect
    let result = timeout(
        Duration::from_secs(1),
        tokio::net::TcpStream::connect(mock.addr())
    ).await;
    
    assert!(result.is_ok(), "Should be able to connect to mock reader");
    assert!(result.unwrap().is_ok(), "Connection should succeed");
    
    mock.shutdown().await.expect("Failed to shutdown");
}

#[tokio::test]
async fn test_mock_reader_sends_handshake() {
    // Phase 1 validation: Does mock send connection handshake?
    let mock = MockLlrpReader::start().await.expect("Failed to start mock reader");
    
    let mut stream = tokio::net::TcpStream::connect(mock.addr())
        .await
        .expect("Failed to connect");
    
    // Read first message (should be READER_EVENT_NOTIFICATION)
    let mut header = [0u8; 10];
    tokio::io::AsyncReadExt::read_exact(&mut stream, &mut header)
        .await
        .expect("Failed to read header");
    
    // Extract message type from header (bytes 0-1, bits 6-15)
    let type_header = u16::from_be_bytes([header[0], header[1]]);
    let msg_type = type_header & 0x03FF;
    
    assert_eq!(msg_type, 63, "First message should be READER_EVENT_NOTIFICATION (type 63)");
    
    mock.shutdown().await.expect("Failed to shutdown");
}

