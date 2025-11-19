//! End-to-End Flow Tests
//!
//! Tests real-world message sequences and workflows that will be used
//! with actual LLRP readers in production.

use llrp_rs::*;
use std::io::Cursor;

mod common;

// Test message IDs
const TEST_MSG_ID_1: u32 = 1001;
const TEST_MSG_ID_2: u32 = 1002;
const TEST_MSG_ID_3: u32 = 1003;
const TEST_MSG_ID_4: u32 = 1004;
const TEST_MSG_ID_5: u32 = 1005;

// ============================================================================
// READER INITIALIZATION FLOW
// ============================================================================

#[test]
fn test_reader_initialization_sequence() {
    // This tests the complete sequence to configure and start a reader
    // Spec: Sections 12 (Capabilities), 13 (Config), 10 (ROSpec)
    
    // Step 1: GET_READER_CAPABILITIES
    let get_caps = GetReaderCapabilities {
        requested_data: Getreadercapabilitiesrequesteddata::All.into(),
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    get_caps.encode(&mut buf, TEST_MSG_ID_1).expect("Encode GET_READER_CAPABILITIES");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = GetReaderCapabilities::decode(&mut cursor)
        .expect("Decode GET_READER_CAPABILITIES");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.requested_data, Getreadercapabilitiesrequesteddata::All.into());
    
    // Step 2: GET_READER_CAPABILITIES_RESPONSE (simulated reader response)
    // Note: We create a minimal response - actual readers would include more details
    let caps_response = GetReaderCapabilitiesResponse {
        llrp_status: Llrpstatus {
            status_code: 0, // M_Success
            error_description: String::new(),
            field_error: None,
            parameter_error: None,
        },
        general_device_capabilities: None,  // Optional - simplify for now
        llrp_capabilities: None,
        regulatory_capabilities: None,
        air_protocol_llrp_capabilities: None,
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    caps_response.encode(&mut buf, TEST_MSG_ID_1).expect("Encode response");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = GetReaderCapabilitiesResponse::decode(&mut cursor)
        .expect("Decode response");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.llrp_status.status_code, 0);
    
    // Step 3: SET_READER_CONFIG (configure antennas)
    let set_config = SetReaderConfig {
        reset_to_factory_default: false,
        reader_event_notification_spec: None,
        antenna_properties: vec![],
        antenna_configuration: vec![],
        ro_report_spec: None,
        access_report_spec: None,
        keepalive_spec: None,
        gpo_write_data: vec![],
        gpi_port_current_state: vec![],
        events_and_reports: None,
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    set_config.encode(&mut buf, TEST_MSG_ID_2).expect("Encode SET_READER_CONFIG");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = SetReaderConfig::decode(&mut cursor)
        .expect("Decode SET_READER_CONFIG");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert!(!decoded.reset_to_factory_default);
    
    // Step 4: ADD_ROSPEC
    let add_rospec = AddRospec {
        ro_spec: common::test_rospec(),
    };
    
    let mut buf = Vec::new();
    add_rospec.encode(&mut buf, TEST_MSG_ID_3).expect("Encode ADD_ROSPEC");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddRospec::decode(&mut cursor).expect("Decode ADD_ROSPEC");
    
    assert_eq!(msg_id, TEST_MSG_ID_3);
    assert_eq!(decoded.ro_spec.ro_spec_id, 1);
    assert_eq!(decoded.ro_spec.current_state, Rospecstate::Disabled.into());
    
    // Step 5: ENABLE_ROSPEC
    let enable_rospec = EnableRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    enable_rospec.encode(&mut buf, TEST_MSG_ID_4).expect("Encode ENABLE_ROSPEC");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = EnableRospec::decode(&mut cursor).expect("Decode ENABLE_ROSPEC");
    
    assert_eq!(msg_id, TEST_MSG_ID_4);
    assert_eq!(decoded.ro_spec_id, 1);
    
    // Step 6: START_ROSPEC
    let start_rospec = StartRospec {
        ro_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    start_rospec.encode(&mut buf, TEST_MSG_ID_5).expect("Encode START_ROSPEC");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = StartRospec::decode(&mut cursor).expect("Decode START_ROSPEC");
    
    assert_eq!(msg_id, TEST_MSG_ID_5);
    assert_eq!(decoded.ro_spec_id, 1);
}

#[test]
fn test_get_reader_capabilities_all_types() {
    // Test all RequestedData variants
    // Spec: Section 12.1.1
    
    let test_cases = vec![
        (Getreadercapabilitiesrequesteddata::All, "All"),
        (Getreadercapabilitiesrequesteddata::GeneralDeviceCapabilities, "GeneralDevice"),
        (Getreadercapabilitiesrequesteddata::LlrpCapabilities, "LLRP"),
        (Getreadercapabilitiesrequesteddata::RegulatoryCapabilities, "Regulatory"),
        (Getreadercapabilitiesrequesteddata::LlrpAirProtocolCapabilities, "AirProtocol"),
    ];
    
    for (requested_data, name) in test_cases {
        let msg = GetReaderCapabilities {
            requested_data: requested_data.into(),
            custom: vec![],
        };
        
        let mut buf = Vec::new();
        msg.encode(&mut buf, TEST_MSG_ID_1).expect(&format!("Encode {}", name));
        
        let mut cursor = Cursor::new(&buf);
        let (decoded, msg_id) = GetReaderCapabilities::decode(&mut cursor)
            .expect(&format!("Decode {}", name));
        
        assert_eq!(msg_id, TEST_MSG_ID_1);
        assert_eq!(decoded.requested_data, requested_data.into());
    }
}

// ============================================================================
// TAG REPORTING FLOW
// ============================================================================

#[test]
fn test_ro_access_report_with_multiple_tags() {
    // Test RO_ACCESS_REPORT with multiple tag reports
    // This is the primary message we'll receive from readers
    // Spec: Section 13.2.6
    
    // Create tag reports for 3 tags
    let tag_reports = vec![
        // Tag 1: 96-bit EPC
        Tagreportdata {
            epc_parameter: Epcdata {
                epc: vec![0x30, 0x39, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0x12, 0x34],
            },
            ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
            spec_index: Some(Specindex { spec_index: 0 }),
            inventory_parameter_spec_id: Some(Inventoryparameterspecid { 
                inventory_parameter_spec_id: 1 
            }),
            antenna_id: Some(Antennaid { antenna_id: 1 }),
            peak_rssi: Some(Peakrssi { peak_rssi: -45 }),
            channel_index: Some(Channelindex { channel_index: 5 }),
            first_seen_timestamp_utc: Some(Firstseentimestamputc {
                microseconds: 1700000000000000,
            }),
            first_seen_timestamp_uptime: None,
            last_seen_timestamp_utc: Some(Lastseentimestamputc {
                microseconds: 1700000001000000,
            }),
            last_seen_timestamp_uptime: None,
            tag_seen_count: Some(Tagseencount { tag_count: 10 }),
            air_protocol_tag_data: vec![],
            access_spec_id: None,
            access_command_op_spec_result: vec![],
            custom: vec![],
        },
        // Tag 2: Different EPC, different antenna
        Tagreportdata {
            epc_parameter: Epcdata {
                epc: vec![0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66],
            },
            ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
            spec_index: Some(Specindex { spec_index: 0 }),
            inventory_parameter_spec_id: Some(Inventoryparameterspecid {
                inventory_parameter_spec_id: 1
            }),
            antenna_id: Some(Antennaid { antenna_id: 2 }),
            peak_rssi: Some(Peakrssi { peak_rssi: -52 }),
            channel_index: Some(Channelindex { channel_index: 5 }),
            first_seen_timestamp_utc: Some(Firstseentimestamputc {
                microseconds: 1700000000500000,
            }),
            first_seen_timestamp_uptime: None,
            last_seen_timestamp_utc: Some(Lastseentimestamputc {
                microseconds: 1700000001500000,
            }),
            last_seen_timestamp_uptime: None,
            tag_seen_count: Some(Tagseencount { tag_count: 5 }),
            air_protocol_tag_data: vec![],
            access_spec_id: None,
            access_command_op_spec_result: vec![],
            custom: vec![],
        },
        // Tag 3: Minimal data (only EPC)
        Tagreportdata {
            epc_parameter: Epcdata {
                epc: vec![0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0, 0x11, 0x22, 0x33, 0x44],
            },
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
            air_protocol_tag_data: vec![],
            access_spec_id: None,
            access_command_op_spec_result: vec![],
            custom: vec![],
        },
    ];
    
    let report = RoAccessReport {
        tag_report_data: tag_reports,
        rf_survey_report_data: vec![],
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    report.encode(&mut buf, TEST_MSG_ID_1).expect("Encode RO_ACCESS_REPORT");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = RoAccessReport::decode(&mut cursor)
        .expect("Decode RO_ACCESS_REPORT");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.tag_report_data.len(), 3, "Should have 3 tag reports");
    
    // Verify Tag 1
    let tag1 = &decoded.tag_report_data[0];
    assert_eq!(tag1.epc_parameter.epc.len(), 12);
    assert_eq!(tag1.antenna_id.as_ref().unwrap().antenna_id, 1);
    assert_eq!(tag1.peak_rssi.as_ref().unwrap().peak_rssi, -45);
    assert_eq!(tag1.tag_seen_count.as_ref().unwrap().tag_count, 10);
    
    // Verify Tag 2
    let tag2 = &decoded.tag_report_data[1];
    assert_eq!(tag2.antenna_id.as_ref().unwrap().antenna_id, 2);
    assert_eq!(tag2.peak_rssi.as_ref().unwrap().peak_rssi, -52);
    
    // Verify Tag 3 (minimal)
    let tag3 = &decoded.tag_report_data[2];
    assert_eq!(tag3.epc_parameter.epc.len(), 12);
    assert!(tag3.antenna_id.is_none());
    assert!(tag3.peak_rssi.is_none());
}

#[test]
fn test_ro_access_report_empty() {
    // Test RO_ACCESS_REPORT with no tags
    // This can happen when ROSpec completes but no tags were seen
    
    let report = RoAccessReport {
        tag_report_data: vec![],
        rf_survey_report_data: vec![],
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    report.encode(&mut buf, TEST_MSG_ID_1).expect("Encode empty report");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = RoAccessReport::decode(&mut cursor)
        .expect("Decode empty report");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.tag_report_data.len(), 0);
    assert_eq!(decoded.rf_survey_report_data.len(), 0);
}

#[test]
fn test_ro_access_report_single_tag() {
    // Test with exactly one tag (common case)
    
    let tag_report = Tagreportdata {
        epc_parameter: Epcdata {
            epc: vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01],
        },
        ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
        spec_index: Some(Specindex { spec_index: 0 }),
        inventory_parameter_spec_id: Some(Inventoryparameterspecid {
            inventory_parameter_spec_id: 1
        }),
        antenna_id: Some(Antennaid { antenna_id: 1 }),
        peak_rssi: Some(Peakrssi { peak_rssi: -35 }),
        channel_index: None,
        first_seen_timestamp_utc: Some(Firstseentimestamputc {
            microseconds: 1700000000000000,
        }),
        first_seen_timestamp_uptime: None,
        last_seen_timestamp_utc: Some(Lastseentimestamputc {
            microseconds: 1700000000100000,
        }),
        last_seen_timestamp_uptime: None,
        tag_seen_count: Some(Tagseencount { tag_count: 1 }),
        air_protocol_tag_data: vec![],
        access_spec_id: None,
        access_command_op_spec_result: vec![],
        custom: vec![],
    };
    
    let report = RoAccessReport {
        tag_report_data: vec![tag_report],
        rf_survey_report_data: vec![],
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    report.encode(&mut buf, TEST_MSG_ID_1).expect("Encode single tag report");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = RoAccessReport::decode(&mut cursor)
        .expect("Decode single tag report");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.tag_report_data.len(), 1);
    
    let tag = &decoded.tag_report_data[0];
    assert_eq!(tag.epc_parameter.epc.len(), 12);
    assert_eq!(tag.antenna_id.as_ref().unwrap().antenna_id, 1);
    assert_eq!(tag.peak_rssi.as_ref().unwrap().peak_rssi, -35);
}

// ============================================================================
// CLIENT_REQUEST_OP FLOW (Space Factory Feature)
// ============================================================================

#[test]
fn test_client_request_op_bidirectional_flow() {
    // Test the complete interactive tag operation flow
    // Spec: Section 16.1.45 (CLIENT_REQUEST_OP), 16.1.46 (CLIENT_REQUEST_OP_RESPONSE)
    
    // Scenario: Reader encounters a tag during AccessSpec execution and needs client decision
    // Step 1: Reader sends CLIENT_REQUEST_OP with tag data
    let epc_data = vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    
    let client_request_op = ClientRequestOp {
        tag_report_data: Tagreportdata {
            epc_parameter: Epcdata {
                epc: epc_data.clone(),
            },
            ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
            spec_index: Some(Specindex { spec_index: 0 }),
            inventory_parameter_spec_id: Some(Inventoryparameterspecid {
                inventory_parameter_spec_id: 1
            }),
            antenna_id: Some(Antennaid { antenna_id: 1 }),
            peak_rssi: Some(Peakrssi { peak_rssi: -40 }),
            channel_index: None,
            first_seen_timestamp_utc: Some(Firstseentimestamputc {
                microseconds: 1700000000000000,
            }),
            first_seen_timestamp_uptime: None,
            last_seen_timestamp_utc: None,
            last_seen_timestamp_uptime: None,
            tag_seen_count: Some(Tagseencount { tag_count: 1 }),
            air_protocol_tag_data: vec![],
            access_spec_id: Some(Accessspecid { access_spec_id: 1 }),
            access_command_op_spec_result: vec![],
            custom: vec![],
        },
    };
    
    let mut buf = Vec::new();
    client_request_op.encode(&mut buf, TEST_MSG_ID_1)
        .expect("Encode CLIENT_REQUEST_OP");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = ClientRequestOp::decode(&mut cursor)
        .expect("Decode CLIENT_REQUEST_OP");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.tag_report_data.epc_parameter.epc, epc_data);
    assert_eq!(decoded.tag_report_data.ro_spec_id.as_ref().unwrap().ro_spec_id, 1);
    assert_eq!(decoded.tag_report_data.access_spec_id.as_ref().unwrap().access_spec_id, 1);
    
    // Step 2: Client responds with CLIENT_REQUEST_OP_RESPONSE
    // (Client has made a decision - send back operations to perform)
    let client_response = ClientRequestOpResponse {
        client_request_response: Clientrequestresponse {
            access_spec_id: 1,
            epc_parameter: Epcdata {
                epc: epc_data.clone(),
            },
            // Operations the reader should perform (e.g., write data to tag)
            access_command_op_spec: vec![
                LlrpParameter::Clientrequestopspec(Clientrequestopspec {
                    op_spec_id: 100,
                }),
            ],
        },
    };
    
    let mut buf = Vec::new();
    client_response.encode(&mut buf, TEST_MSG_ID_2)
        .expect("Encode CLIENT_REQUEST_OP_RESPONSE");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = ClientRequestOpResponse::decode(&mut cursor)
        .expect("Decode CLIENT_REQUEST_OP_RESPONSE");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.client_request_response.access_spec_id, 1);
    assert_eq!(decoded.client_request_response.epc_parameter.epc, epc_data);
    assert_eq!(decoded.client_request_response.access_command_op_spec.len(), 1);
}

#[test]
fn test_client_request_op_with_accessspec() {
    // Test CLIENT_REQUEST_OP in the context of a complete AccessSpec
    // This shows how the interactive operation fits into the larger workflow
    
    // Step 1: Create AccessSpec with ClientRequestOpSpec
    let access_spec = common::test_accessspec();
    
    // Verify the AccessSpec structure
    assert_eq!(access_spec.access_spec_id, 1);
    assert_eq!(access_spec.current_state, false, "AccessSpec starts disabled");
    
    // Step 2: Add AccessSpec
    let add_accessspec = AddAccessspec {
        access_spec: access_spec,
    };
    
    let mut buf = Vec::new();
    add_accessspec.encode(&mut buf, TEST_MSG_ID_1)
        .expect("Encode ADD_ACCESSSPEC");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = AddAccessspec::decode(&mut cursor)
        .expect("Decode ADD_ACCESSSPEC");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.access_spec.access_spec_id, 1);
    
    // Step 3: Enable AccessSpec
    let enable_accessspec = EnableAccessspec {
        access_spec_id: 1,
    };
    
    let mut buf = Vec::new();
    enable_accessspec.encode(&mut buf, TEST_MSG_ID_2)
        .expect("Encode ENABLE_ACCESSSPEC");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = EnableAccessspec::decode(&mut cursor)
        .expect("Decode ENABLE_ACCESSSPEC");
    
    assert_eq!(msg_id, TEST_MSG_ID_2);
    assert_eq!(decoded.access_spec_id, 1);
    
    // Now when tags are detected with matching filter, 
    // reader will send CLIENT_REQUEST_OP for each tag
}

#[test]
fn test_client_request_op_multiple_sequential() {
    // Test multiple CLIENT_REQUEST_OP messages for different tags
    // Simulates real-world scenario: multiple tags enter portal simultaneously
    
    let tags = vec![
        vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01],
        vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02],
        vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03],
    ];
    
    for (idx, epc) in tags.iter().enumerate() {
        let op_spec_id = 100 + idx as u16;
        
        // Reader sends CLIENT_REQUEST_OP for each tag
        let request = ClientRequestOp {
            tag_report_data: Tagreportdata {
                epc_parameter: Epcdata {
                    epc: epc.clone(),
                },
                ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
                spec_index: Some(Specindex { spec_index: 0 }),
                inventory_parameter_spec_id: Some(Inventoryparameterspecid {
                    inventory_parameter_spec_id: 1
                }),
                antenna_id: Some(Antennaid { antenna_id: 1 }),
                peak_rssi: Some(Peakrssi { peak_rssi: -40 }),
                channel_index: None,
                first_seen_timestamp_utc: Some(Firstseentimestamputc {
                    microseconds: 1700000000000000 + (idx as u64 * 100000),
                }),
                first_seen_timestamp_uptime: None,
                last_seen_timestamp_utc: None,
                last_seen_timestamp_uptime: None,
                tag_seen_count: Some(Tagseencount { tag_count: 1 }),
                air_protocol_tag_data: vec![],
                access_spec_id: Some(Accessspecid { access_spec_id: 1 }),
                access_command_op_spec_result: vec![],
                custom: vec![],
            },
        };
        
        let mut buf = Vec::new();
        request.encode(&mut buf, TEST_MSG_ID_1 + idx as u32)
            .expect(&format!("Encode CLIENT_REQUEST_OP {}", idx));
        
        let mut cursor = Cursor::new(&buf);
        let (decoded, msg_id) = ClientRequestOp::decode(&mut cursor)
            .expect(&format!("Decode CLIENT_REQUEST_OP {}", idx));
        
        assert_eq!(msg_id, TEST_MSG_ID_1 + idx as u32);
        assert_eq!(decoded.tag_report_data.epc_parameter.epc, *epc);
        
        // Client responds to each with different operations
        let response = ClientRequestOpResponse {
            client_request_response: Clientrequestresponse {
                access_spec_id: 1,
                epc_parameter: Epcdata {
                    epc: epc.clone(),
                },
                access_command_op_spec: vec![
                    LlrpParameter::Clientrequestopspec(Clientrequestopspec {
                        op_spec_id,
                    }),
                    LlrpParameter::Custom(Custom {
                        vendor_identifier: 12345,
                        parameter_subtype: 1,
                        data: vec![idx as u8], // Different custom data for each tag
                    }),
                ],
            },
        };
        
        let mut buf = Vec::new();
        response.encode(&mut buf, TEST_MSG_ID_1 + idx as u32)
            .expect(&format!("Encode CLIENT_REQUEST_OP_RESPONSE {}", idx));
        
        let mut cursor = Cursor::new(&buf);
        let (decoded, _) = ClientRequestOpResponse::decode(&mut cursor)
            .expect(&format!("Decode CLIENT_REQUEST_OP_RESPONSE {}", idx));
        
        assert_eq!(decoded.client_request_response.access_spec_id, 1);
        assert_eq!(decoded.client_request_response.epc_parameter.epc, *epc);
    }
}

#[test]
fn test_client_request_op_result_in_report() {
    // Test that CLIENT_REQUEST_OP results appear in RO_ACCESS_REPORT
    // After client responds, reader includes the result in the tag report
    
    let tag_report = Tagreportdata {
        epc_parameter: Epcdata {
            epc: vec![0xE2, 0x00, 0x34, 0x12, 0x01, 0x59, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01],
        },
        ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
        spec_index: Some(Specindex { spec_index: 0 }),
        inventory_parameter_spec_id: Some(Inventoryparameterspecid {
            inventory_parameter_spec_id: 1
        }),
        antenna_id: Some(Antennaid { antenna_id: 1 }),
        peak_rssi: Some(Peakrssi { peak_rssi: -40 }),
        channel_index: None,
        first_seen_timestamp_utc: Some(Firstseentimestamputc {
            microseconds: 1700000000000000,
        }),
        first_seen_timestamp_uptime: None,
        last_seen_timestamp_utc: Some(Lastseentimestamputc {
            microseconds: 1700000001000000,
        }),
        last_seen_timestamp_uptime: None,
        tag_seen_count: Some(Tagseencount { tag_count: 1 }),
        air_protocol_tag_data: vec![],
        access_spec_id: Some(Accessspecid { access_spec_id: 1 }),
        // The result of the CLIENT_REQUEST_OP operation
        access_command_op_spec_result: vec![
            LlrpParameter::Clientrequestopspecresult(Clientrequestopspecresult {
                op_spec_id: 100,
            }),
        ],
        custom: vec![],
    };
    
    let report = RoAccessReport {
        tag_report_data: vec![tag_report],
        rf_survey_report_data: vec![],
        custom: vec![],
    };
    
    let mut buf = Vec::new();
    report.encode(&mut buf, TEST_MSG_ID_1)
        .expect("Encode RO_ACCESS_REPORT with CLIENT_REQUEST result");
    
    let mut cursor = Cursor::new(&buf);
    let (decoded, msg_id) = RoAccessReport::decode(&mut cursor)
        .expect("Decode RO_ACCESS_REPORT");
    
    assert_eq!(msg_id, TEST_MSG_ID_1);
    assert_eq!(decoded.tag_report_data.len(), 1);
    
    let tag = &decoded.tag_report_data[0];
    assert_eq!(tag.access_spec_id.as_ref().unwrap().access_spec_id, 1);
    assert_eq!(tag.access_command_op_spec_result.len(), 1, 
        "Should have CLIENT_REQUEST result");
    
    // Verify the result is a ClientRequestOpSpecResult
    match &tag.access_command_op_spec_result[0] {
        LlrpParameter::Clientrequestopspecresult(result) => {
            assert_eq!(result.op_spec_id, 100);
        }
        _ => panic!("Expected ClientRequestOpSpecResult"),
    }
}

