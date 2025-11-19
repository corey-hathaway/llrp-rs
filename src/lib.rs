// LLRP Protocol Implementation
//
// This library provides LLRP 1.0.1 protocol types and codecs.

mod error;
mod types;
mod decode_helpers;
pub mod bitpack;
pub mod framing;
pub mod client;

pub use error::{LlrpError, Result};
pub use types::*;
pub use client::{LlrpClient, LlrpEvent};
pub use decode_helpers::{parameter_type_name, message_type_name};

// Internal helpers
pub(crate) use decode_helpers::*;
