//! Responder implementations for mock reader
//! 
//! Defines how the mock reader responds to incoming LLRP messages.

use llrp_rs::*;
use super::templates;

/// Trait for defining how mock responds to messages
pub trait Responder: Send + Sync {
    /// Return response message, or None for no response
    fn respond(&self, msg: &LlrpMessage) -> Option<LlrpMessage>;
}

/// Default: Success responses for all messages
pub struct DefaultResponder;

impl Responder for DefaultResponder {
    fn respond(&self, msg: &LlrpMessage) -> Option<LlrpMessage> {
        match msg {
            LlrpMessage::GetReaderCapabilities(_) => {
                Some(LlrpMessage::GetReaderCapabilitiesResponse(
                    templates::default_capabilities()
                ))
            }
            LlrpMessage::SetReaderConfig(_) => {
                Some(LlrpMessage::SetReaderConfigResponse(
                    templates::success_set_reader_config_response()
                ))
            }
            LlrpMessage::AddRospec(_) => {
                Some(LlrpMessage::AddRospecResponse(
                    templates::success_add_rospec_response()
                ))
            }
            LlrpMessage::EnableRospec(_) => {
                Some(LlrpMessage::EnableRospecResponse(
                    templates::success_enable_rospec_response()
                ))
            }
            LlrpMessage::StartRospec(_) => {
                Some(LlrpMessage::StartRospecResponse(
                    templates::success_start_rospec_response()
                ))
            }
            LlrpMessage::StopRospec(_) => {
                Some(LlrpMessage::StopRospecResponse(
                    templates::success_stop_rospec_response()
                ))
            }
            LlrpMessage::DeleteRospec(_) => {
                Some(LlrpMessage::DeleteRospecResponse(
                    templates::success_delete_rospec_response()
                ))
            }
            LlrpMessage::AddAccessspec(_) => {
                Some(LlrpMessage::AddAccessspecResponse(
                    templates::success_add_accessspec_response()
                ))
            }
            LlrpMessage::EnableAccessspec(_) => {
                Some(LlrpMessage::EnableAccessspecResponse(
                    templates::success_enable_accessspec_response()
                ))
            }
            LlrpMessage::DeleteAccessspec(_) => {
                Some(LlrpMessage::DeleteAccessspecResponse(
                    templates::success_delete_accessspec_response()
                ))
            }
            LlrpMessage::Keepalive(_) => {
                Some(LlrpMessage::KeepaliveAck(templates::keepalive_ack()))
            }
            LlrpMessage::CloseConnection(_) => {
                Some(LlrpMessage::CloseConnectionResponse(
                    templates::close_connection_response()
                ))
            }
            // No response for these message types
            _ => None,
        }
    }
}

/// Always returns errors (for error path testing)
pub struct ErrorResponder {
    pub error_code: Statuscode,
}

impl Responder for ErrorResponder {
    fn respond(&self, msg: &LlrpMessage) -> Option<LlrpMessage> {
        let error_status = templates::error_status(self.error_code, "Simulated error");
        
        match msg {
            LlrpMessage::AddRospec(_) => {
                Some(LlrpMessage::AddRospecResponse(AddRospecResponse {
                    llrp_status: error_status,
                }))
            }
            LlrpMessage::EnableRospec(_) => {
                Some(LlrpMessage::EnableRospecResponse(EnableRospecResponse {
                    llrp_status: error_status,
                }))
            }
            LlrpMessage::StartRospec(_) => {
                Some(LlrpMessage::StartRospecResponse(StartRospecResponse {
                    llrp_status: error_status,
                }))
            }
            LlrpMessage::SetReaderConfig(_) => {
                Some(LlrpMessage::SetReaderConfigResponse(SetReaderConfigResponse {
                    llrp_status: error_status,
                }))
            }
            // For other messages, just use default behavior
            _ => DefaultResponder.respond(msg),
        }
    }
}

