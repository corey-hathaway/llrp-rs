use llrp_rs::*;
use std::io::Cursor;

#[test]
fn test_client_request_op_message() {
    // Create a TagReportData with minimal required fields
    let epc_data = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC];
    let epc_param = Epcdata { epc: epc_data.clone() };
    
    let tag_data = Tagreportdata {
        epc_parameter: epc_param,
        ro_spec_id: None,
        spec_index: None,
        inventory_parameter_spec_id: None,
        antenna_id: None,
        peak_rssi: None,
        channel_index: None,
        first_seen_timestamp_utc: None,
        first_seen_timestamp_uptime: None,
        last_seen_timestamp_utc: None,
        last_seen_timestamp_uptime: None,
        tag_seen_count: None,
        air_protocol_tag_data: Vec::new(),
        access_spec_id: None,
        access_command_op_spec_result: Vec::new(),
        custom: Vec::new(),
    };
    
    let msg = ClientRequestOp {
        tag_report_data: tag_data,
    };
    
    // Encode
    let mut buffer = Vec::new();
    msg.encode(&mut buffer, 123).expect("Failed to encode CLIENT_REQUEST_OP");
    
    // Verify message header
    let header = u16::from_be_bytes([buffer[0], buffer[1]]);
    let version = (header >> 10) & 0x07;
    let msg_type = header & 0x03FF;
    
    assert_eq!(version, 1, "LLRP version should be 1");
    assert_eq!(msg_type, 45, "Message type should be 45 (CLIENT_REQUEST_OP)");
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let (decoded, msg_id) = ClientRequestOp::decode(&mut cursor)
        .expect("Failed to decode CLIENT_REQUEST_OP");
    
    assert_eq!(msg_id, 123);
    
    // Verify EPC data
    assert_eq!(decoded.tag_report_data.epc_parameter.epc, epc_data);
}

#[test]
fn test_client_request_op_response_message() {
    let epc_data = vec![0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
    let epc_param = Epcdata { epc: epc_data };
    
    let response = Clientrequestresponse {
        access_spec_id: 100,
        epc_parameter: epc_param,
        access_command_op_spec: Vec::new(), // Empty list = cancel operation
    };
    
    let msg = ClientRequestOpResponse {
        client_request_response: response,
    };
    
    // Encode
    let mut buffer = Vec::new();
    msg.encode(&mut buffer, 456).expect("Failed to encode CLIENT_REQUEST_OP_RESPONSE");
    
    // Verify message type
    let header = u16::from_be_bytes([buffer[0], buffer[1]]);
    let msg_type = header & 0x03FF;
    assert_eq!(msg_type, 55, "Message type should be 55 (CLIENT_REQUEST_OP_RESPONSE)");
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let (decoded, msg_id) = ClientRequestOpResponse::decode(&mut cursor)
        .expect("Failed to decode CLIENT_REQUEST_OP_RESPONSE");
    
    assert_eq!(msg_id, 456);
    assert_eq!(decoded.client_request_response.access_spec_id, 100);
}

#[test]
fn test_client_request_opspec_parameter() {
    let opspec = Clientrequestopspec {
        op_spec_id: 42,
    };
    
    // Encode
    let mut buffer = Vec::new();
    opspec.encode(&mut buffer).expect("Failed to encode ClientRequestOpSpec");
    
    // Verify TLV header (type 210)
    let type_header = u16::from_be_bytes([buffer[0], buffer[1]]);
    let param_type = type_header & 0x03FF;
    assert_eq!(param_type, 210, "Parameter type should be 210");
    assert_eq!(buffer[0] & 0x80, 0, "Bit 0 should be 0 for TLV");
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Clientrequestopspec::decode(&mut cursor)
        .expect("Failed to decode ClientRequestOpSpec");
    
    assert_eq!(decoded.op_spec_id, 42);
}

#[test]
fn test_client_request_opspec_result_tv_parameter() {
    let result = Clientrequestopspecresult {
        op_spec_id: 99,
    };
    
    // Verify it's TV-encoded
    assert_eq!(Clientrequestopspecresult::TYPE_NUM, 15);
    assert_eq!(Clientrequestopspecresult::IS_TV_ENCODED, true);
    
    // Encode
    let mut buffer = Vec::new();
    result.encode(&mut buffer).expect("Failed to encode ClientRequestOpSpecResult");
    
    // Verify TV header (1 byte)
    assert_eq!(buffer.len(), 1 + 2, "TV parameter: 1 byte header + 2 byte u16");
    let tv_header = buffer[0];
    assert_eq!(tv_header & 0x80, 0x80, "Bit 0 should be 1 for TV");
    assert_eq!(tv_header & 0x7F, 15, "Type should be 15");
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Clientrequestopspecresult::decode(&mut cursor)
        .expect("Failed to decode ClientRequestOpSpecResult");
    
    assert_eq!(decoded.op_spec_id, 99);
}

#[test]
fn test_client_request_response_parameter() {
    let epc_data = vec![0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0x11, 0x22, 0x33, 0x44];
    let epc_param = Epcdata { epc: epc_data.clone() };
    
    let response = Clientrequestresponse {
        access_spec_id: 200,
        epc_parameter: epc_param,
        access_command_op_spec: Vec::new(),
    };
    
    // Encode
    let mut buffer = Vec::new();
    response.encode(&mut buffer).expect("Failed to encode ClientRequestResponse");
    
    // Verify TLV header (type 211)
    let type_header = u16::from_be_bytes([buffer[0], buffer[1]]);
    let param_type = type_header & 0x03FF;
    assert_eq!(param_type, 211, "Parameter type should be 211");
    
    // Decode
    let mut cursor = Cursor::new(&buffer);
    let decoded = Clientrequestresponse::decode(&mut cursor)
        .expect("Failed to decode ClientRequestResponse");
    
    assert_eq!(decoded.access_spec_id, 200);
    assert_eq!(decoded.epc_parameter.epc, epc_data);
}

