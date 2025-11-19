use llrp_rs::*;
use std::io::Cursor;

#[test]
fn test_decode_parameter_tv_by_type_num() {
    // Create an EPC-96 TV parameter
    let epc_data = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC];
    let original_epc96 = Epc96 { epc: epc_data };
    
    let mut buffer = Vec::new();
    original_epc96.encode(&mut buffer).expect("Failed to encode EPC-96");
    
    // Decode using type registry
    let mut cursor = Cursor::new(&buffer);
    let param = decode_parameter(&mut cursor, Epc96::TYPE_NUM).expect("Failed to decode parameter");
    
    // Verify it's the right type
    assert_eq!(param.type_num(), Epc96::TYPE_NUM);
    assert_eq!(param.name(), Epc96::NAME);
    
    // Extract the EPC-96 and verify data
    match param {
        LlrpParameter::Epc96(epc) => {
            assert_eq!(epc.epc, epc_data);
        }
        _ => panic!("Expected Epc96 parameter"),
    }
}

#[test]
fn test_decode_parameter_tlv_by_type_num() {
    // Create a UTCTimestamp TLV parameter
    let timestamp_us = 1234567890123456u64;
    let original_timestamp = Utctimestamp { microseconds: timestamp_us };
    
    let mut buffer = Vec::new();
    original_timestamp.encode(&mut buffer).expect("Failed to encode UTCTimestamp");
    
    // Decode using type registry
    let mut cursor = Cursor::new(&buffer);
    let param = decode_parameter(&mut cursor, Utctimestamp::TYPE_NUM).expect("Failed to decode parameter");
    
    // Verify it's the right type
    assert_eq!(param.type_num(), Utctimestamp::TYPE_NUM);
    assert_eq!(param.name(), Utctimestamp::NAME);
    
    // Extract the timestamp and verify data
    match param {
        LlrpParameter::Utctimestamp(ts) => {
            assert_eq!(ts.microseconds, timestamp_us);
        }
        _ => panic!("Expected Utctimestamp parameter"),
    }
}

#[test]
fn test_decode_parameter_unknown_type() {
    let buffer = Vec::new();
    let mut cursor = Cursor::new(&buffer[..]);
    let result = decode_parameter(&mut cursor, 9999);
    
    assert!(result.is_err());
    match result {
        Err(LlrpError::UnknownParameterType(t)) => {
            assert_eq!(t, 9999);
        }
        _ => panic!("Expected UnknownParameterType error"),
    }
}

#[test]
fn test_decode_next_parameter_tv() {
    // Create an AntennaID TV parameter (type 1)
    let antenna_id = 5u16;
    let original_antenna = Antennaid { antenna_id: antenna_id };
    
    let mut buffer = Vec::new();
    original_antenna.encode(&mut buffer).expect("Failed to encode AntennaID");
    
    // Decode using decode_next_parameter
    let mut cursor = Cursor::new(&buffer);
    let param = decode_next_parameter(&mut cursor).expect("Failed to decode next parameter");
    
    // Verify it's the right type
    assert_eq!(param.type_num(), Antennaid::TYPE_NUM);
    assert_eq!(param.name(), Antennaid::NAME);
    
    // Extract and verify
    match param {
        LlrpParameter::Antennaid(antenna) => {
            assert_eq!(antenna.antenna_id, antenna_id);
        }
        _ => panic!("Expected Antennaid parameter"),
    }
}

#[test]
fn test_decode_next_parameter_tlv() {
    // Create a UTCTimestamp TLV parameter
    let timestamp_us = 9876543210987654u64;
    let original_timestamp = Utctimestamp { microseconds: timestamp_us };
    
    let mut buffer = Vec::new();
    original_timestamp.encode(&mut buffer).expect("Failed to encode UTCTimestamp");
    
    // Decode using decode_next_parameter
    let mut cursor = Cursor::new(&buffer);
    let param = decode_next_parameter(&mut cursor).expect("Failed to decode next parameter");
    
    // Verify it's the right type
    assert_eq!(param.type_num(), Utctimestamp::TYPE_NUM);
    
    // Extract and verify
    match param {
        LlrpParameter::Utctimestamp(ts) => {
            assert_eq!(ts.microseconds, timestamp_us);
        }
        _ => panic!("Expected Utctimestamp parameter"),
    }
}

#[test]
fn test_llrp_parameter_encode() {
    // Create an EPC-96 wrapped in LlrpParameter enum
    let epc_data = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55];
    let epc96 = Epc96 { epc: epc_data };
    let param = LlrpParameter::Epc96(epc96.clone());
    
    // Encode using the enum's encode method
    let mut buffer = Vec::new();
    param.encode(&mut buffer).expect("Failed to encode LlrpParameter");
    
    // Decode directly as EPC-96 and verify
    let mut cursor = Cursor::new(&buffer);
    let decoded_epc = Epc96::decode(&mut cursor).expect("Failed to decode EPC-96");
    
    assert_eq!(decoded_epc.epc, epc_data);
}

#[test]
fn test_llrp_parameter_byte_length() {
    // Test TV parameter byte length
    let antenna = Antennaid { antenna_id: 3 };
    let param = LlrpParameter::Antennaid(antenna.clone());
    
    assert_eq!(param.byte_length(), antenna.byte_length());
    assert_eq!(param.byte_length(), 1 + 2); // 1-byte header + 2-byte field
    
    // Test TLV parameter byte length
    let timestamp = Utctimestamp { microseconds: 123456789 };
    let param = LlrpParameter::Utctimestamp(timestamp.clone());
    
    assert_eq!(param.byte_length(), timestamp.byte_length());
    assert_eq!(param.byte_length(), 4 + 8); // 4-byte header + 8-byte field
}

#[test]
fn test_multiple_parameters_in_sequence() {
    // Encode multiple parameters sequentially
    let mut buffer = Vec::new();
    
    let antenna = Antennaid { antenna_id: 1 };
    antenna.encode(&mut buffer).expect("Failed to encode antenna");
    
    let epc_data = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C];
    let epc = Epc96 { epc: epc_data };
    epc.encode(&mut buffer).expect("Failed to encode EPC");
    
    let timestamp = Utctimestamp { microseconds: 555555555 };
    timestamp.encode(&mut buffer).expect("Failed to encode timestamp");
    
    // Decode them back using type registry
    let mut cursor = Cursor::new(&buffer);
    
    let param1 = decode_next_parameter(&mut cursor).expect("Failed to decode param 1");
    match param1 {
        LlrpParameter::Antennaid(a) => assert_eq!(a.antenna_id, 1),
        _ => panic!("Expected Antennaid"),
    }
    
    let param2 = decode_next_parameter(&mut cursor).expect("Failed to decode param 2");
    match param2 {
        LlrpParameter::Epc96(e) => assert_eq!(e.epc, epc_data),
        _ => panic!("Expected Epc96"),
    }
    
    let param3 = decode_next_parameter(&mut cursor).expect("Failed to decode param 3");
    match param3 {
        LlrpParameter::Utctimestamp(t) => assert_eq!(t.microseconds, 555555555),
        _ => panic!("Expected Utctimestamp"),
    }
}

#[test]
fn test_custom_parameter_with_registry() {
    // Test Custom parameter (type 1023) with vendor data
    let custom = Custom {
        vendor_identifier: 12345,
        parameter_subtype: 67890,
        data: vec![0xAA, 0xBB, 0xCC, 0xDD],
    };
    
    let mut buffer = Vec::new();
    custom.encode(&mut buffer).expect("Failed to encode Custom");
    
    // Decode using type registry
    let mut cursor = Cursor::new(&buffer);
    let param = decode_parameter(&mut cursor, Custom::TYPE_NUM).expect("Failed to decode Custom");
    
    match param {
        LlrpParameter::Custom(c) => {
            assert_eq!(c.vendor_identifier, 12345);
            assert_eq!(c.parameter_subtype, 67890);
            assert_eq!(c.data, vec![0xAA, 0xBB, 0xCC, 0xDD]);
        }
        _ => panic!("Expected Custom parameter"),
    }
}

