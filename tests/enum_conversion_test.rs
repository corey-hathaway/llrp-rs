use llrp_rs::*;
use std::convert::TryFrom;

#[test]
fn test_enum_from_conversion() {
    // Test From<Enum> for integer (encoding direction)
    let air_protocol = Airprotocols::Epcglobalclass1gen2;
    let value: u8 = air_protocol.into();
    assert_eq!(value, 1);
    
    let unspecified = Airprotocols::Unspecified;
    let value: u8 = unspecified.into();
    assert_eq!(value, 0);
}

#[test]
fn test_enum_try_from_valid() {
    // Test TryFrom<integer> for Enum (decoding direction) with valid values
    let air_protocol = Airprotocols::try_from(1).expect("Failed to convert valid value");
    assert_eq!(air_protocol, Airprotocols::Epcglobalclass1gen2);
    
    let unspecified = Airprotocols::try_from(0).expect("Failed to convert valid value");
    assert_eq!(unspecified, Airprotocols::Unspecified);
}

#[test]
fn test_enum_try_from_invalid() {
    // Test TryFrom<integer> for Enum with invalid value
    let result = Airprotocols::try_from(99);
    assert!(result.is_err());
    
    let err_msg = result.unwrap_err().to_string();
    assert!(err_msg.contains("Invalid Airprotocols value"));
    assert!(err_msg.contains("99"));
}

#[test]
fn test_enum_round_trip() {
    // Test that enum -> int -> enum preserves value
    let original = Getreadercapabilitiesrequesteddata::LlrpCapabilities;
    let as_int: u8 = original.into();
    let back_to_enum = Getreadercapabilitiesrequesteddata::try_from(as_int)
        .expect("Failed to round-trip enum");
    assert_eq!(original, back_to_enum);
}

#[test]
fn test_all_airprotocols_variants() {
    // Test all variants of AirProtocols enum
    let variants = vec![
        (0, Airprotocols::Unspecified),
        (1, Airprotocols::Epcglobalclass1gen2),
    ];
    
    for (value, expected) in variants {
        // Test TryFrom
        let result = Airprotocols::try_from(value).expect("Failed to convert");
        assert_eq!(result, expected);
        
        // Test From (reverse direction)
        let back_to_int: u8 = expected.into();
        assert_eq!(back_to_int, value);
    }
}

#[test]
fn test_all_rospecstate_variants() {
    // Test RoSpecState enum (has more variants)
    let test_cases = vec![
        (0, Rospecstate::Disabled),
        (1, Rospecstate::Inactive),
        (2, Rospecstate::Active),
    ];
    
    for (value, expected) in test_cases {
        let result = Rospecstate::try_from(value).expect("Failed to convert");
        assert_eq!(result, expected);
        
        let back_to_int: u8 = expected.into();
        assert_eq!(back_to_int, value);
    }
}

#[test]
fn test_enum_in_context() {
    // Demonstrate usage in a realistic context
    fn process_air_protocol(protocol: Airprotocols) {
        match protocol {
            Airprotocols::Unspecified => {
                // Handle unspecified
            }
            Airprotocols::Epcglobalclass1gen2 => {
                // Handle C1G2
            }
        }
    }
    
    // Decode from wire format
    let from_reader: u8 = 1; // From RFID reader
    let protocol = Airprotocols::try_from(from_reader).expect("Invalid protocol");
    process_air_protocol(protocol);
    
    // Encode to wire format
    let to_send = Airprotocols::Epcglobalclass1gen2;
    let wire_value: u8 = to_send.into();
    assert_eq!(wire_value, 1);
}

#[test]
fn test_enum_error_handling() {
    // Test comprehensive error handling
    let invalid_values = vec![2, 3, 10, 255];
    
    for invalid in invalid_values {
        let result = Airprotocols::try_from(invalid);
        assert!(result.is_err(), "Value {} should be invalid", invalid);
        
        match result {
            Err(LlrpError::InvalidData(msg)) => {
                assert!(msg.contains("Invalid Airprotocols value"));
                assert!(msg.contains(&invalid.to_string()));
            }
            _ => panic!("Expected InvalidData error"),
        }
    }
}

