//! Common test utilities for llrp-rs integration tests

use llrp_rs::*;

/// Create a minimal valid ROSpec for testing
/// 
/// Starts in Disabled state per LLRP spec requirement
pub fn test_rospec() -> Rospec {
    Rospec {
        ro_spec_id: 1,
        priority: 0,
        current_state: Rospecstate::Disabled.into(),
        ro_boundary_spec: Roboundaryspec {
            ro_spec_start_trigger: Rospecstarttrigger {
                ro_spec_start_trigger_type: Rospecstarttriggertype::Null.into(),
                gpi_trigger_value: None,
                periodic_trigger_value: None,
            },
            ro_spec_stop_trigger: Rospecstoptrigger {
                ro_spec_stop_trigger_type: Rospecstoptriggertype::Null.into(),
                duration_trigger_value: 0,
                gpi_trigger_value: None,
            },
        },
        spec_parameter: vec![],
        ro_report_spec: None,
    }
}

/// Create a minimal valid AccessSpec for testing
///
/// Starts in Disabled state (false) per LLRP spec requirement
pub fn test_accessspec() -> Accessspec {
    Accessspec {
        access_spec_id: 1,
        antenna_id: 1,
        protocol_id: Airprotocols::Epcglobalclass1gen2.into(),
        current_state: false, // Disabled
        ro_spec_id: 1,
        access_spec_stop_trigger: Accessspecstoptrigger {
            access_spec_stop_trigger: Accessspecstoptriggertype::Null.into(),
            operation_count_value: 0,
        },
        access_command: Accesscommand {
            air_protocol_tag_spec: C1g2tagspec {
                c1g2target_tag: vec![], // Note: c1g2 stays together (no underscore)
            },
            access_command_op_spec: vec![],
            custom: vec![],
        },
        access_report_spec: None,
        custom: vec![],
    }
}
