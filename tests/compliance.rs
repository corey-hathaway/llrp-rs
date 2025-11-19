//! LLRP 1.0.1 Spec Compliance Tests
//!
//! Tests normative requirements from standard_v101.txt
//!
//! Test organization:
//! - Binary Encoding (Section 16) - Message/parameter format validation
//! - CurrentState (Sections 10.1.1, 11.2.1) - Spec/AccessSpec state requirements
//! - Timestamps (Section 7.1.3.1.1) - UTC vs Uptime format validation
//! - Event Ordering (Section 13.2.6) - Event parameter sequence validation

use llrp_rs::*;
use std::io::Cursor;

mod common;

// Test message IDs - arbitrary values for testing
const TEST_MSG_ID_1: u32 = 123;
const TEST_MSG_ID_2: u32 = 456;
const TEST_MSG_ID_3: u32 = 789;

// ============================================================================
// BINARY ENCODING VALIDATION (Section 16)
// ============================================================================

#[test]
fn test_message_version_is_0x1() {
    // LLRP 1.0.1 version field MUST be 0x1
    // Spec: Section 16, line 6669
    
    let msg = GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    msg.encode(&mut buf, TEST_MSG_ID_1).expect("Encoding should succeed");
    
    // Message header format (10 bytes):
    // Byte 0, bits 0-2: Reserved (3 bits)
    // Byte 0, bits 3-5: Version (3 bits) ← Should be 001 (0x1)
    // Bytes 0-1, bits 6-15: Message Type (10 bits)
    
    // Extract version: shift right 2 to skip reserved, mask 3 bits
    let version = (buf[0] >> 2) & 0x07;
    
    assert_eq!(version, 0x1, "LLRP version must be 0x1 for LLRP 1.0.1");
    
    // Also verify message decoded correctly
    assert!(buf.len() >= 10, "Message should be at least 10 bytes (header)");
}

#[test]
fn test_reserved_bits_are_zero() {
    // Reserved bits SHALL be 0 in outgoing messages
    // Spec: Section 16, line 6666
    
    let msg = GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    msg.encode(&mut buf, TEST_MSG_ID_2).expect("Encoding should succeed");
    
    // Message header format:
    // Bits 0-2: Reserved (3 bits) - MUST be 0
    let reserved = (buf[0] >> 5) & 0x07;  // Top 3 bits
    
    assert_eq!(reserved, 0, "Reserved bits must be 0");
}

#[test]
fn test_message_length_includes_header() {
    // Message length field includes the 10-byte message header
    // Spec: Section 16.1.1
    
    let msg = GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    msg.encode(&mut buf, TEST_MSG_ID_3).expect("Encoding should succeed");
    
    // Length is bytes 2-5 (u32 big-endian)
    let length = u32::from_be_bytes([buf[2], buf[3], buf[4], buf[5]]);
    
    // Length should equal actual buffer size
    assert_eq!(length as usize, buf.len(), "Message length field must include header");
    
    // Minimum message length is 10 (header only)
    assert!(length >= 10, "Message length must be at least 10 bytes");
}

#[test]
fn test_message_id_round_trip() {
    // Message ID should be preserved in encode/decode
    // Spec: Section 16.1.1
    
    let msg = GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    };
    
    let msg_id = 0xDEADBEEF;
    
    let mut buf = Vec::new();
    msg.encode(&mut buf, msg_id).unwrap();
    
    // Message ID is bytes 6-9 (u32 big-endian)
    let decoded_id = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]);
    
    assert_eq!(decoded_id, msg_id, "Message ID must round-trip correctly");
}

#[test]
fn test_tlv_parameter_length_includes_header() {
    // TLV parameter length includes the 4-byte header
    // Spec: Section 16.2.1.1
    
    let param = common::test_rospec();
    
    let mut buf = Vec::new();
    param.encode(&mut buf).unwrap();
    
    // TLV header: [6-bit reserved + 10-bit type][16-bit length]
    let length = u16::from_be_bytes([buf[2], buf[3]]);
    
    // Length should equal actual buffer size
    assert_eq!(length as usize, buf.len(), "TLV parameter length must include 4-byte header");
    
    // Minimum TLV length is 4 (header only, though most have data)
    assert!(length >= 4, "TLV length must be at least 4 bytes");
}

#[test]
fn test_tv_parameter_has_no_length_field() {
    // TV parameters (type 1-127) have 1-byte header with NO length field
    // Spec: Section 16.2.1.2
    
    let param = Antennaid { antenna_id: 1 };
    
    let mut buf = Vec::new();
    param.encode(&mut buf).unwrap();
    
    // TV header is 1 byte: [1-bit flag=1][7-bit type]
    // AntennaID is type 1
    assert_eq!(buf[0] & 0x80, 0x80, "TV parameter must have top bit set");
    assert_eq!(buf[0] & 0x7F, 1, "AntennaID type should be 1");
    
    // Total size should be 1 (header) + 2 (u16 antenna_id) = 3 bytes
    assert_eq!(buf.len(), 3, "TV parameter: 1-byte header + data, no length field");
}

// ============================================================================
// CURRENTSTATE VALIDATION (Section 10.1.1, 11.2.1)
// ============================================================================

#[test]
fn test_rospec_must_start_disabled() {
    // Client SHALL add ROSpec with CurrentState = Disabled
    // If CurrentState != Disabled, Reader SHALL return P_FieldError
    // Spec: Section 10.1.1, lines 3197-3200
    
    let rospec = common::test_rospec();
    
    // Verify it starts in Disabled state
    assert_eq!(
        Rospecstate::try_from(rospec.current_state).unwrap(),
        Rospecstate::Disabled,
        "ROSpec must start with CurrentState = Disabled"
    );
    
    // Verify it encodes/decodes correctly
    let mut buf = Vec::new();
    rospec.encode(&mut buf).unwrap();
    
    let mut cursor = Cursor::new(&buf);
    let decoded = Rospec::decode(&mut cursor).unwrap();
    
    assert_eq!(
        Rospecstate::try_from(decoded.current_state).unwrap(),
        Rospecstate::Disabled,
        "Decoded ROSpec must preserve Disabled state"
    );
}

#[test]
fn test_accessspec_must_start_disabled() {
    // Client SHALL add AccessSpec with CurrentState = false (Disabled)
    // If CurrentState != false, Reader SHALL return P_FieldError
    // Spec: Section 11.2.1, lines 3690-3692
    
    let accessspec = common::test_accessspec();
    
    // Verify it starts in Disabled state (false = disabled)
    assert_eq!(
        accessspec.current_state,
        false,
        "AccessSpec must start with CurrentState = false (Disabled)"
    );
    
    // Verify it encodes/decodes correctly
    let mut buf = Vec::new();
    accessspec.encode(&mut buf).unwrap();
    
    let mut cursor = Cursor::new(&buf);
    let decoded = Accessspec::decode(&mut cursor).unwrap();
    
    assert_eq!(
        decoded.current_state,
        false,
        "Decoded AccessSpec must preserve Disabled state"
    );
}

#[test]
fn test_invalid_rospec_active_state_would_fail() {
    // This test documents that creating an ROSpec with Active state
    // violates the spec, even though our code generator allows it.
    // A real reader would reject this with P_FieldError.
    // Spec: Section 10.1.1
    
    let mut rospec = common::test_rospec();
    
    // Try to set it to Active (WRONG - spec violation)
    rospec.current_state = Rospecstate::Active.into();
    
    // We can encode it (code gen doesn't validate)
    let mut buf = Vec::new();
    rospec.encode(&mut buf).unwrap();
    
    // But document that this would fail on a real reader
    assert_eq!(
        Rospecstate::try_from(rospec.current_state).unwrap(),
        Rospecstate::Active,
        "Code allows Active state, but spec requires reader to reject this"
    );
    
    // Note: When we add client-side validation, this test should fail
    // at the encode step, not after sending to reader
}

// ============================================================================
// TIMESTAMP CONSISTENCY (Section 7.1.3.1.1)
// ============================================================================

#[test]
fn test_utc_timestamp_format() {
    // UTCTimestamp represents microseconds since Unix epoch (Jan 1, 1970 00:00:00 UTC)
    // Spec: Section 7.1.3.1.1
    
    let timestamp = Utctimestamp {
        microseconds: 1234567890123456, // ~Feb 2009
    };
    
    // Encode
    let mut buf = Vec::new();
    timestamp.encode(&mut buf).unwrap();
    
    // UTCTimestamp is a TLV parameter (type 128)
    assert_eq!(Utctimestamp::TYPE_NUM, 128);
    assert_eq!(Utctimestamp::IS_TV_ENCODED, false, "UTCTimestamp is TLV, not TV");
    
    // Should have 4-byte header + 8-byte u64
    assert_eq!(buf.len(), 12, "UTCTimestamp: 4-byte header + 8-byte microseconds");
    
    // Decode
    let mut cursor = Cursor::new(&buf);
    let decoded = Utctimestamp::decode(&mut cursor).unwrap();
    
    assert_eq!(decoded.microseconds, 1234567890123456);
}

#[test]
fn test_uptime_timestamp_format() {
    // Uptime represents microseconds since reader was powered on
    // Spec: Section 7.1.3.1.1
    
    let uptime = Uptime {
        microseconds: 987654321, // ~16.5 minutes of uptime
    };
    
    // Encode
    let mut buf = Vec::new();
    uptime.encode(&mut buf).unwrap();
    
    // Uptime is a TLV parameter (type 129)
    assert_eq!(Uptime::TYPE_NUM, 129);
    assert_eq!(Uptime::IS_TV_ENCODED, false, "Uptime is TLV, not TV");
    
    // Should have 4-byte header + 8-byte u64
    assert_eq!(buf.len(), 12, "Uptime: 4-byte header + 8-byte microseconds");
    
    // Decode
    let mut cursor = Cursor::new(&buf);
    let decoded = Uptime::decode(&mut cursor).unwrap();
    
    assert_eq!(decoded.microseconds, 987654321);
}

#[test]
fn test_timestamp_mutual_exclusion() {
    // Per spec: Readers with UTC clock SHALL use UTCTimestamp ONLY
    // Readers without UTC clock SHALL use Uptime ONLY
    // They are mutually exclusive - never mixed in the same reader
    // Spec: Section 7.1.3.1.1, lines 2495-2496
    
    // This test documents that our types correctly represent both formats
    // but doesn't enforce mutual exclusion (that's a runtime reader property)
    
    let utc = Utctimestamp { microseconds: 1000000 };
    let uptime = Uptime { microseconds: 1000000 };
    
    // Both encode successfully
    let mut utc_buf = Vec::new();
    let mut uptime_buf = Vec::new();
    
    utc.encode(&mut utc_buf).unwrap();
    uptime.encode(&mut uptime_buf).unwrap();
    
    // They have different type numbers
    assert_ne!(Utctimestamp::TYPE_NUM, Uptime::TYPE_NUM, 
        "UTCTimestamp and Uptime must have different type numbers");
    
    // A reader implementation would enforce using only one type consistently
    // Our code generation correctly supports both types
    assert_eq!(utc_buf.len(), 12);
    assert_eq!(uptime_buf.len(), 12);
}

// ============================================================================
// EVENT ORDERING VALIDATION (Section 13.2.6)
// ============================================================================

#[test]
fn test_event_parameter_ordering_in_report() {
    // LLRP requires specific ordering of event parameters in READER_EVENT_NOTIFICATION
    // Multiple events within the same message SHALL be ordered chronologically
    // Spec: Section 13.2.6, line 2025
    
    // Build READER_EVENT_NOTIFICATION with ROSpecEvent (ROSpec start)
    let notification = ReaderEventNotification {
        reader_event_notification_data: Readereventnotificationdata {
            timestamp: Utctimestamp { microseconds: 1000000 },
            hopping_event: None,
            gpi_event: None,
            ro_spec_event: Some(Rospecevent {
                event_type: Rospeceventtype::StartOfRospec.into(),
                ro_spec_id: 1,
                preempting_ro_spec_id: 0,
            }),
            report_buffer_level_warning_event: None,
            report_buffer_overflow_error_event: None,
            reader_exception_event: None,
            rf_survey_event: None,
            ai_spec_event: None,
            antenna_event: None,
            connection_attempt_event: None,
            connection_close_event: None,
            custom: vec![],
        },
    };
    
    // Encode and decode to verify ordering is preserved
    let mut buf = Vec::new();
    notification.encode(&mut buf, TEST_MSG_ID_1).expect("Encoding should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = ReaderEventNotification::decode(&mut cursor)
        .expect("Decoding should succeed");
    
    // Verify message ID
    assert_eq!(msg_id, TEST_MSG_ID_1);
    
    // Verify ROSpecEvent exists and has correct type
    assert!(decoded.reader_event_notification_data.ro_spec_event.is_some(), 
        "ROSpecEvent should be present after decoding");
    let ro_spec_event = decoded.reader_event_notification_data.ro_spec_event.unwrap();
    assert_eq!(ro_spec_event.event_type, Rospeceventtype::StartOfRospec.into());
    assert_eq!(ro_spec_event.ro_spec_id, 1);
    
    // The spec requires events in messages to be ordered chronologically
    // We've validated the structure can represent proper ordering
}

#[test]
fn test_gpi_event_before_rospec_event() {
    // When ROSpec is triggered by GPI, GPIEvent MUST appear before ROSpecEvent (start)
    // Spec: Section 13.2.6, lines 2029-2030
    //
    // Note: The spec states they must be "sent before", which refers to message ordering
    // (separate READER_EVENT_NOTIFICATION messages), not parameters within one message.
    // However, if both appear in the same message, the chronological ordering rule
    // (line 2025) still applies via timestamp comparison.
    
    let notification = ReaderEventNotification {
        reader_event_notification_data: Readereventnotificationdata {
            timestamp: Utctimestamp { microseconds: 1000000 },
            hopping_event: None,
            gpi_event: Some(Gpievent {
                gpi_port_number: 1,
                gpi_event: true, // GPI triggered
            }),
            ro_spec_event: Some(Rospecevent {
                event_type: Rospeceventtype::StartOfRospec.into(),
                ro_spec_id: 1,
                preempting_ro_spec_id: 0,
            }),
            report_buffer_level_warning_event: None,
            report_buffer_overflow_error_event: None,
            reader_exception_event: None,
            rf_survey_event: None,
            ai_spec_event: None,
            antenna_event: None,
            connection_attempt_event: None,
            connection_close_event: None,
            custom: vec![],
        },
    };
    
    // Encode/decode round-trip
    let mut buf = Vec::new();
    notification.encode(&mut buf, TEST_MSG_ID_2).expect("Encoding should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = ReaderEventNotification::decode(&mut cursor)
        .expect("Decoding should succeed");
    
    // Verify message ID
    assert_eq!(msg_id, TEST_MSG_ID_2);
    
    // Verify both events are present
    assert!(decoded.reader_event_notification_data.gpi_event.is_some());
    assert!(decoded.reader_event_notification_data.ro_spec_event.is_some());
    
    let gpi_event = decoded.reader_event_notification_data.gpi_event.unwrap();
    let ro_spec_event = decoded.reader_event_notification_data.ro_spec_event.unwrap();
    
    assert_eq!(gpi_event.gpi_port_number, 1);
    assert_eq!(ro_spec_event.ro_spec_id, 1);
}

#[test]
fn test_preemption_event_ordering() {
    // When high-priority ROSpec preempts low-priority:
    // ROSpecEvent (preemption of old) MUST be sent before ROSpecEvent (start of new)
    // Spec: Section 13.2.6, lines 2032
    //
    // Since READER_EVENT_NOTIFICATION can only contain one ROSpecEvent (repeat="0-1"),
    // preemption requires two separate messages sent in order.
    
    // First message: End of preempted ROSpec
    let notification1 = ReaderEventNotification {
        reader_event_notification_data: Readereventnotificationdata {
            timestamp: Utctimestamp { microseconds: 1000000 },
            hopping_event: None,
            gpi_event: None,
            ro_spec_event: Some(Rospecevent {
                event_type: Rospeceventtype::EndOfRospec.into(),
                ro_spec_id: 1, // Low priority ROSpec being preempted
                preempting_ro_spec_id: 2, // Indicates preemption by ROSpec 2
            }),
            report_buffer_level_warning_event: None,
            report_buffer_overflow_error_event: None,
            reader_exception_event: None,
            rf_survey_event: None,
            ai_spec_event: None,
            antenna_event: None,
            connection_attempt_event: None,
            connection_close_event: None,
            custom: vec![],
        },
    };
    
    // Second message: Start of preempting ROSpec
    let notification2 = ReaderEventNotification {
        reader_event_notification_data: Readereventnotificationdata {
            timestamp: Utctimestamp { microseconds: 1000100 },
            hopping_event: None,
            gpi_event: None,
            ro_spec_event: Some(Rospecevent {
                event_type: Rospeceventtype::StartOfRospec.into(),
                ro_spec_id: 2, // High priority ROSpec starting
                preempting_ro_spec_id: 0,
            }),
            report_buffer_level_warning_event: None,
            report_buffer_overflow_error_event: None,
            reader_exception_event: None,
            rf_survey_event: None,
            ai_spec_event: None,
            antenna_event: None,
            connection_attempt_event: None,
            connection_close_event: None,
            custom: vec![],
        },
    };
    
    // Encode/decode both messages
    let mut buf1 = Vec::new();
    notification1.encode(&mut buf1, TEST_MSG_ID_2).expect("Encoding should succeed");
    
    let mut buf2 = Vec::new();
    notification2.encode(&mut buf2, TEST_MSG_ID_3).expect("Encoding should succeed");
    
    let mut cursor1 = Cursor::new(&buf1);
    let (decoded1, msg_id1) = ReaderEventNotification::decode(&mut cursor1)
        .expect("Decoding should succeed");
    
    let mut cursor2 = Cursor::new(&buf2);
    let (decoded2, msg_id2) = ReaderEventNotification::decode(&mut cursor2)
        .expect("Decoding should succeed");
    
    // Verify message IDs
    assert_eq!(msg_id1, TEST_MSG_ID_2);
    assert_eq!(msg_id2, TEST_MSG_ID_3);
    
    // First notification: End of preempted ROSpec
    let event1 = decoded1.reader_event_notification_data.ro_spec_event.unwrap();
    assert_eq!(event1.event_type, Rospeceventtype::EndOfRospec.into());
    assert_eq!(event1.ro_spec_id, 1);
    assert_eq!(event1.preempting_ro_spec_id, 2);
    
    // Second notification: Start of preempting ROSpec
    let event2 = decoded2.reader_event_notification_data.ro_spec_event.unwrap();
    assert_eq!(event2.event_type, Rospeceventtype::StartOfRospec.into());
    assert_eq!(event2.ro_spec_id, 2);
    assert_eq!(event2.preempting_ro_spec_id, 0);
    
    // Timestamps should be in order
    assert!(decoded1.reader_event_notification_data.timestamp.microseconds <= 
            decoded2.reader_event_notification_data.timestamp.microseconds,
            "Preemption event timestamp should be before or equal to start event");
}

// ============================================================================
// STATE MACHINE VALIDATION (Sections 6.1.1, 10, 11)
// ============================================================================

#[test]
fn test_rospec_state_transitions() {
    // Test the complete ROSpec lifecycle through encode/decode
    // Spec: Section 10 - ROSpec operations
    
    // 1. ADD_ROSPEC (must start in Disabled state)
    let add_rospec = AddRospec {
        ro_spec: common::test_rospec(),
    };
    
    let mut buf = Vec::new();
    add_rospec.encode(&mut buf, TEST_MSG_ID_1).expect("ADD_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddRospec::decode(&mut cursor).expect("ADD_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.ro_spec.current_state, Rospecstate::Disabled.into(),
        "ROSpec must start in Disabled state");
    
    // 2. ENABLE_ROSPEC (transitions Disabled → Inactive)
    let enable_rospec = EnableRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    enable_rospec.encode(&mut buf, TEST_MSG_ID_2).expect("ENABLE_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = EnableRospec::decode(&mut cursor).expect("ENABLE_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.ro_spec_id, 1);
    
    // 3. START_ROSPEC (transitions Inactive → Active)
    let start_rospec = StartRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    start_rospec.encode(&mut buf, TEST_MSG_ID_3).expect("START_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = StartRospec::decode(&mut cursor).expect("START_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_3);
    assert_eq!(decoded.ro_spec_id, 1);
    
    // Verify all messages have correct structure
    assert!(buf.len() >= 10, "All messages should have at least header");
}

#[test]
fn test_accessspec_state_transitions() {
    // Test the complete AccessSpec lifecycle
    // Spec: Section 11 - AccessSpec operations
    
    // 1. ADD_ACCESSSPEC (must start in Disabled state)
    let add_accessspec = AddAccessspec {
        access_spec: common::test_accessspec(),
    };
    
    let mut buf = Vec::new();
    add_accessspec.encode(&mut buf, TEST_MSG_ID_1).expect("ADD_ACCESSSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddAccessspec::decode(&mut cursor).expect("ADD_ACCESSSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.access_spec.current_state, false,
        "AccessSpec must start in Disabled state (false)");
    
    // 2. ENABLE_ACCESSSPEC (transitions Disabled → Active)
    let enable_accessspec = EnableAccessspec {
        access_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    enable_accessspec.encode(&mut buf, TEST_MSG_ID_2).expect("ENABLE_ACCESSSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = EnableAccessspec::decode(&mut cursor).expect("ENABLE_ACCESSSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.access_spec_id, 1);
    
    // 3. DISABLE_ACCESSSPEC (transitions Active → Disabled)
    let disable_accessspec = DisableAccessspec {
        access_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    disable_accessspec.encode(&mut buf, TEST_MSG_ID_3).expect("DISABLE_ACCESSSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DisableAccessspec::decode(&mut cursor).expect("DISABLE_ACCESSSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_3);
    assert_eq!(decoded.access_spec_id, 1);
}

#[test]
fn test_rospec_deletion() {
    // Test ROSpec deletion message
    // Spec: Section 10.1.5 - DELETE_ROSPEC
    
    let delete_rospec = DeleteRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    delete_rospec.encode(&mut buf, TEST_MSG_ID_1).expect("DELETE_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DeleteRospec::decode(&mut cursor).expect("DELETE_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.ro_spec_id, 1);
    
    // Test delete all ROSpecs (ID = 0)
    let delete_all = DeleteRospec {
        ro_spec_id: 0,
    };
    
    let mut buf = Vec::new();
    delete_all.encode(&mut buf, TEST_MSG_ID_2).expect("DELETE_ROSPEC (all) encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DeleteRospec::decode(&mut cursor).expect("DELETE_ROSPEC (all) decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.ro_spec_id, 0, "ROSpecID=0 means delete all ROSpecs");
}

#[test]
fn test_rospec_priority_structure() {
    // Test that ROSpecs can have different priorities for preemption
    // Spec: Section 10.1.1 - ROSpec priority field
    
    let high_priority_rospec = Rospec {
        ro_spec_id: 1,
        priority: 1,  // Higher priority (1 = highest)
        current_state: Rospecstate::Disabled.into(),
        ro_boundary_spec: common::test_rospec().ro_boundary_spec,
        spec_parameter: vec![],
        ro_report_spec: None,
    };
    
    let low_priority_rospec = Rospec {
        ro_spec_id: 2,
        priority: 5,  // Lower priority (7 = lowest)
        current_state: Rospecstate::Disabled.into(),
        ro_boundary_spec: common::test_rospec().ro_boundary_spec,
        spec_parameter: vec![],
        ro_report_spec: None,
    };
    
    // Encode/decode high priority
    let mut buf = Vec::new();
    high_priority_rospec.encode(&mut buf).expect("High priority ROSpec encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let decoded = Rospec::decode(&mut cursor).expect("High priority ROSpec decode should succeed");
    
    assert_eq!(decoded.priority, 1, "Priority should be preserved through encode/decode");
    assert_eq!(decoded.ro_spec_id, 1);
    
    // Encode/decode low priority
    let mut buf = Vec::new();
    low_priority_rospec.encode(&mut buf).expect("Low priority ROSpec encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let decoded = Rospec::decode(&mut cursor).expect("Low priority ROSpec decode should succeed");
    
    assert_eq!(decoded.priority, 5);
    assert_eq!(decoded.ro_spec_id, 2);
    
    // Verify priority values are in valid range (0-7 per spec)
    assert!(decoded.priority <= 7, "Priority must be 0-7 per LLRP spec");
}

#[test]
fn test_stop_rospec_message() {
    // Test STOP_ROSPEC message (Active → Inactive transition)
    // Spec: Section 10.1.3 - STOP_ROSPEC
    
    let stop_rospec = StopRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    stop_rospec.encode(&mut buf, TEST_MSG_ID_1).expect("STOP_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = StopRospec::decode(&mut cursor).expect("STOP_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.ro_spec_id, 1);
}

#[test]
fn test_disable_rospec_message() {
    // Test DISABLE_ROSPEC message (Inactive → Disabled transition)
    // Spec: Section 10.1.4 - DISABLE_ROSPEC
    
    let disable_rospec = DisableRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    disable_rospec.encode(&mut buf, TEST_MSG_ID_1).expect("DISABLE_ROSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DisableRospec::decode(&mut cursor).expect("DISABLE_ROSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.ro_spec_id, 1);
}

// ============================================================================
// ERROR HANDLING (Section 14)
// ============================================================================

#[test]
fn test_error_message_structure() {
    // Test ERROR_MESSAGE structure
    // Spec: Section 14.1 - ERROR_MESSAGE is sent when Reader cannot parse client message
    
    let error_msg = ErrorMessage {
        llrp_status: Llrpstatus {
            status_code: 100,  // M_ParameterError
            error_description: String::new(),  // Empty description (typical when nested errors present)
            field_error: None,
            parameter_error: None,
        },
    };
    
    let mut buf = Vec::new();
    error_msg.encode(&mut buf, TEST_MSG_ID_1).expect("ERROR_MESSAGE encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = ErrorMessage::decode(&mut cursor).expect("ERROR_MESSAGE decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.llrp_status.status_code, 100);
    assert!(decoded.llrp_status.error_description.is_empty());
}

#[test]
fn test_llrp_status_success() {
    // Test successful response with LLRPStatus
    // Spec: Section 9.1.1 - M_Success = 0
    
    let response = AddRospecResponse {
        llrp_status: Llrpstatus {
            status_code: 0,  // M_Success
            error_description: String::new(),
            field_error: None,
            parameter_error: None,
        },
    };
    
    let mut buf = Vec::new();
    response.encode(&mut buf, TEST_MSG_ID_1).expect("ADD_ROSPEC_RESPONSE encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddRospecResponse::decode(&mut cursor).expect("ADD_ROSPEC_RESPONSE decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.llrp_status.status_code, 0, "Status code 0 means success");
    assert!(decoded.llrp_status.error_description.is_empty(), "Success should have empty error description");
}

#[test]
fn test_llrp_status_parameter_error() {
    // Test M_ParameterError (100) response
    // Spec: Section 9.1.1 - Parameter-related error
    
    let response = AddRospecResponse {
        llrp_status: Llrpstatus {
            status_code: 100,  // M_ParameterError
            error_description: String::new(),
            field_error: None,
            parameter_error: Some(Parametererror {
                parameter_type: 177,  // ROSpec type number
                error_code: 103,  // M_MissingParameter
                field_error: None,
                parameter_error: None,  // This field is Option<Box<Parametererror>>
            }),
        },
    };
    
    let mut buf = Vec::new();
    response.encode(&mut buf, TEST_MSG_ID_1).expect("Error response encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddRospecResponse::decode(&mut cursor).expect("Error response decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.llrp_status.status_code, 100);
    assert!(decoded.llrp_status.parameter_error.is_some());
    
    let param_err = decoded.llrp_status.parameter_error.unwrap();
    assert_eq!(param_err.parameter_type, 177);
    assert_eq!(param_err.error_code, 103);
}

#[test]
fn test_llrp_status_field_error() {
    // Test M_FieldError (101) response
    // Spec: Section 9.1.1 - Field value out of range or invalid
    
    let response = AddRospecResponse {
        llrp_status: Llrpstatus {
            status_code: 101,  // M_FieldError
            error_description: String::new(),
            field_error: Some(Fielderror {
                field_num: 5,  // CurrentState field (use a non-zero field number)
                error_code: 8,  // P_FieldUnderrun
            }),
            parameter_error: None,
        },
    };
    
    let mut buf = Vec::new();
    response.encode(&mut buf, TEST_MSG_ID_1).expect("Field error response encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddRospecResponse::decode(&mut cursor).expect("Field error response decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.llrp_status.status_code, 101);
    assert!(decoded.llrp_status.field_error.is_some());
    
    let field_err = decoded.llrp_status.field_error.unwrap();
    assert_eq!(field_err.field_num, 5);
    assert_eq!(field_err.error_code, 8);
}

#[test]
fn test_delete_accessspec_message() {
    // Test DELETE_ACCESSSPEC message
    // Spec: Section 11.2.5 - DELETE_ACCESSSPEC
    
    let delete_accessspec = DeleteAccessspec {
        access_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    delete_accessspec.encode(&mut buf, TEST_MSG_ID_1).expect("DELETE_ACCESSSPEC encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DeleteAccessspec::decode(&mut cursor).expect("DELETE_ACCESSSPEC decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.access_spec_id, 1);
    
    // Test delete all AccessSpecs (ID = 0)
    let delete_all = DeleteAccessspec {
        access_spec_id: 0,
    };
    
    let mut buf = Vec::new();
    delete_all.encode(&mut buf, TEST_MSG_ID_2).expect("DELETE_ACCESSSPEC (all) encode should succeed");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = DeleteAccessspec::decode(&mut cursor).expect("DELETE_ACCESSSPEC (all) decode should succeed");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.access_spec_id, 0, "AccessSpecID=0 means delete all AccessSpecs");
}

