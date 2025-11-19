//! Message template builders for mock reader
//! 
//! Provides pre-configured LLRP messages for testing.

use llrp_rs::*;

/// Success LLRPStatus
pub fn success_status() -> Llrpstatus {
    Llrpstatus {
        status_code: Statuscode::MSuccess.into(),
        error_description: String::new(),
        field_error: None,
        parameter_error: None,
    }
}

/// Error LLRPStatus
pub fn error_status(code: Statuscode, desc: &str) -> Llrpstatus {
    Llrpstatus {
        status_code: code.into(),
        error_description: desc.to_string(),
        field_error: None,
        parameter_error: None,
    }
}

/// Generic success response for ADD_ROSPEC
pub fn success_add_rospec_response() -> AddRospecResponse {
    AddRospecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for ENABLE_ROSPEC
pub fn success_enable_rospec_response() -> EnableRospecResponse {
    EnableRospecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for START_ROSPEC
pub fn success_start_rospec_response() -> StartRospecResponse {
    StartRospecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for STOP_ROSPEC
pub fn success_stop_rospec_response() -> StopRospecResponse {
    StopRospecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for DELETE_ROSPEC
pub fn success_delete_rospec_response() -> DeleteRospecResponse {
    DeleteRospecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for SET_READER_CONFIG
pub fn success_set_reader_config_response() -> SetReaderConfigResponse {
    SetReaderConfigResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for ADD_ACCESSSPEC
pub fn success_add_accessspec_response() -> AddAccessspecResponse {
    AddAccessspecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for ENABLE_ACCESSSPEC
pub fn success_enable_accessspec_response() -> EnableAccessspecResponse {
    EnableAccessspecResponse {
        llrp_status: success_status(),
    }
}

/// Generic success response for DELETE_ACCESSSPEC
pub fn success_delete_accessspec_response() -> DeleteAccessspecResponse {
    DeleteAccessspecResponse {
        llrp_status: success_status(),
    }
}

/// CLOSE_CONNECTION_RESPONSE
pub fn close_connection_response() -> CloseConnectionResponse {
    CloseConnectionResponse {
        llrp_status: success_status(),
    }
}

/// Default reader capabilities (minimal)
pub fn default_capabilities() -> GetReaderCapabilitiesResponse {
    GetReaderCapabilitiesResponse {
        llrp_status: success_status(),
        general_device_capabilities: Some(Generaldevicecapabilities {
            max_number_of_antenna_supported: 4,
            can_set_antenna_properties: false,
            has_utc_clock_capability: true,
            device_manufacturer_name: 0,
            model_name: 0,
            reader_firmware_version: "MockReader-1.0".to_string(),
            receive_sensitivity_table_entry: vec![],
            per_antenna_receive_sensitivity_range: vec![],
            gpio_capabilities: Gpiocapabilities {
                num_gp_is: 0,
                num_gp_os: 0,
            },
            per_antenna_air_protocol: vec![],
        }),
        llrp_capabilities: None,
        regulatory_capabilities: None,
        air_protocol_llrp_capabilities: None,
        custom: vec![],
    }
}

/// Simple tag report (single tag)
pub fn simple_tag_report(epc: Vec<u8>) -> RoAccessReport {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64;
    
    RoAccessReport {
        tag_report_data: vec![
            Tagreportdata {
                epc_parameter: Epcdata { epc },
                ro_spec_id: Some(Rospecid { ro_spec_id: 1 }),
                spec_index: Some(Specindex { spec_index: 0 }),
                inventory_parameter_spec_id: Some(Inventoryparameterspecid {
                    inventory_parameter_spec_id: 1
                }),
                antenna_id: Some(Antennaid { antenna_id: 1 }),
                peak_rssi: Some(Peakrssi { peak_rssi: -45 }),
                channel_index: None,
                first_seen_timestamp_utc: Some(Firstseentimestamputc {
                    microseconds: now,
                }),
                first_seen_timestamp_uptime: None,
                last_seen_timestamp_utc: None,
                last_seen_timestamp_uptime: None,
                tag_seen_count: Some(Tagseencount { tag_count: 1 }),
                air_protocol_tag_data: vec![],
                access_spec_id: None,
                access_command_op_spec_result: vec![],
                custom: vec![],
            },
        ],
        rf_survey_report_data: vec![],
        custom: vec![],
    }
}

/// Connection handshake message (READER_EVENT_NOTIFICATION with ConnectionAttemptEvent)
pub fn connection_event() -> ReaderEventNotification {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64;
    
    ReaderEventNotification {
        reader_event_notification_data: Readereventnotificationdata {
            timestamp: Utctimestamp {
                microseconds: now,
            },
            hopping_event: None,
            gpi_event: None,
            ro_spec_event: None,
            report_buffer_level_warning_event: None,
            report_buffer_overflow_error_event: None,
            reader_exception_event: None,
            rf_survey_event: None,
            ai_spec_event: None,
            antenna_event: None,
            connection_attempt_event: Some(Connectionattemptevent {
                status: u16::from(u8::from(Connectionattemptstatustype::Success)),
            }),
            connection_close_event: None,
            custom: vec![],
        },
    }
}

/// KEEPALIVE_ACK
pub fn keepalive_ack() -> KeepaliveAck {
    KeepaliveAck {}
}

