use llrp_rs::*;
use std::io::Cursor;

#[test]
fn test_tv_parameter_epc96_encode_decode() {
    // EPC-96 is a TV parameter (type 13, in range 1-127)
    let epc_data = [0x30, 0x74, 0x25, 0x7B, 0xF7, 0x19, 0x4E, 0x40, 0x00, 0x00, 0x00, 0x01];
    let epc = Epc96 {
        epc: epc_data,
    };
    
    // Verify TV encoding constants
    assert_eq!(Epc96::TYPE_NUM, 13);
    assert_eq!(Epc96::IS_TV_ENCODED, true);
    assert_eq!(epc.byte_length(), 13); // 1-byte header + 12-byte data
    
    // Encode
    let mut buffer = Vec::new();
    epc.encode(&mut buffer).expect("Failed to encode EPC-96");
    
    // Verify encoded format
    assert_eq!(buffer.len(), 13);
    assert_eq!(buffer[0], 0x8D); // 0x80 (TV flag) | 0x0D (type 13)
    assert_eq!(&buffer[1..], &epc_data);
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Epc96::decode(&mut cursor).expect("Failed to decode EPC-96");
    
    // Verify
    assert_eq!(decoded.epc, epc_data);
}

#[test]
fn test_tv_parameter_antennaid_encode_decode() {
    // AntennaID is a TV parameter (type 1)
    let antenna = Antennaid {
        antenna_id: 1234,
    };
    
    // Verify TV encoding constants
    assert_eq!(Antennaid::TYPE_NUM, 1);
    assert_eq!(Antennaid::IS_TV_ENCODED, true);
    assert_eq!(antenna.byte_length(), 3); // 1-byte header + 2-byte data
    
    // Encode
    let mut buffer = Vec::new();
    antenna.encode(&mut buffer).expect("Failed to encode AntennaID");
    
    // Verify encoded format
    assert_eq!(buffer.len(), 3);
    assert_eq!(buffer[0], 0x81); // 0x80 (TV flag) | 0x01 (type 1)
    assert_eq!(u16::from_be_bytes([buffer[1], buffer[2]]), 1234);
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Antennaid::decode(&mut cursor).expect("Failed to decode AntennaID");
    
    // Verify
    assert_eq!(decoded.antenna_id, 1234);
}

#[test]
fn test_tlv_parameter_utctimestamp_encode_decode() {
    // UTCTimestamp is a TLV parameter (type 128, in range 128-2047)
    let timestamp = Utctimestamp {
        microseconds: 1234567890123456,
    };
    
    // Verify TLV encoding constants
    assert_eq!(Utctimestamp::TYPE_NUM, 128);
    assert_eq!(Utctimestamp::IS_TV_ENCODED, false);
    assert_eq!(timestamp.byte_length(), 12); // 4-byte header + 8-byte data
    
    // Encode
    let mut buffer = Vec::new();
    timestamp.encode(&mut buffer).expect("Failed to encode UTCTimestamp");
    
    // Verify encoded format
    assert_eq!(buffer.len(), 12);
    
    // Check TLV header (4 bytes)
    let type_header = u16::from_be_bytes([buffer[0], buffer[1]]);
    assert_eq!(type_header & 0x8000, 0); // Bit 0 should be 0 for TLV
    assert_eq!(type_header & 0x03FF, 128); // Type should be 128
    
    let length = u16::from_be_bytes([buffer[2], buffer[3]]);
    assert_eq!(length, 12); // Total length including header
    
    let data = u64::from_be_bytes([
        buffer[4], buffer[5], buffer[6], buffer[7],
        buffer[8], buffer[9], buffer[10], buffer[11],
    ]);
    assert_eq!(data, 1234567890123456);
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Utctimestamp::decode(&mut cursor).expect("Failed to decode UTCTimestamp");
    
    // Verify
    assert_eq!(decoded.microseconds, 1234567890123456);
}

#[test]
fn test_tv_parameter_rejects_tlv_format() {
    // Try to decode a TLV-formatted parameter as TV (should fail)
    let mut buffer = Vec::new();
    buffer.extend_from_slice(&[0x00, 0x0D]); // TLV header (bit 0 = 0)
    buffer.extend_from_slice(&[0x00, 0x10]); // Length
    buffer.extend_from_slice(&[0x30, 0x74, 0x25, 0x7B, 0xF7, 0x19, 0x4E, 0x40, 0x00, 0x00, 0x00, 0x01]);
    
    let mut cursor = Cursor::new(&buffer);
    let result = Epc96::decode(&mut cursor);
    
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Expected TV-encoded"));
}

#[test]
fn test_tlv_parameter_rejects_tv_format() {
    // Try to decode a TV-formatted parameter as TLV (should fail)
    let mut buffer = Vec::new();
    buffer.push(0x80); // TV header (bit 0 = 1, type 0)
    buffer.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    
    let mut cursor = Cursor::new(&buffer);
    let result = Utctimestamp::decode(&mut cursor);
    
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("Expected TLV-encoded"));
}

#[test]
fn test_message_version_1() {
    // Test that messages use version 1 for LLRP 1.0.1
    let msg = GetReaderCapabilities {
        requested_data: 0,
        custom: Vec::new(),
    };
    
    // Encode
    let mut buffer = Vec::new();
    msg.encode(&mut buffer, 12345).expect("Failed to encode message");
    
    // Check version in header
    let header = u16::from_be_bytes([buffer[0], buffer[1]]);
    let version = (header >> 10) & 0x07;
    assert_eq!(version, 1, "LLRP version should be 1 for LLRP 1.0.1");
    
    // Decode and verify it accepts version 1
    let mut cursor = Cursor::new(&buffer);
    let (decoded, msg_id) = GetReaderCapabilities::decode(&mut cursor)
        .expect("Failed to decode message with version 1");
    assert_eq!(msg_id, 12345);
    assert_eq!(decoded.requested_data, 0);
}

