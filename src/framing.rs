use tokio::io::{AsyncReadExt, AsyncWriteExt};
use byteorder::{BigEndian, ByteOrder};
use crate::{LlrpMessage, Result, LlrpError};
use std::io::Cursor;

/// Read a complete LLRP message from the stream with proper buffering
/// Handles TCP packet boundaries - messages may arrive in fragments
pub async fn read_message<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<(LlrpMessage, u32)> {
    // 1. Read 10-byte header
    let mut header = [0u8; 10];
    reader.read_exact(&mut header).await?;
    
    // 2. Parse message length from header (bytes 2-5)
    let total_length = BigEndian::read_u32(&header[2..6]) as usize;
    
    // 3. Validate length (sanity check)
    if total_length < 10 {
        return Err(LlrpError::InvalidData(format!(
            "Invalid message length: {} (must be at least 10 bytes)",
            total_length
        )));
    }
    
    if total_length > 1_000_000 {
        return Err(LlrpError::InvalidData(format!(
            "Message too large: {} bytes (max 1MB)",
            total_length
        )));
    }
    
    // 4. Read remaining data (total_length - 10 bytes already read)
    let data_length = total_length - 10;
    let mut data = vec![0u8; data_length];
    reader.read_exact(&mut data).await?;
    
    // 5. Build complete message buffer
    let mut message = Vec::with_capacity(total_length);
    message.extend_from_slice(&header);
    message.extend_from_slice(&data);
    
    // 6. Decode message
    let mut cursor = Cursor::new(&message);
    LlrpMessage::decode(&mut cursor)
}

/// Write a complete LLRP message to the stream
pub async fn write_message<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    msg: &LlrpMessage,
    msg_id: u32,
) -> Result<()> {
    let mut buffer = Vec::new();
    
    // Encode message
    match msg {
        LlrpMessage::CustomMessage(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetReaderCapabilities(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetReaderCapabilitiesResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::AddRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::AddRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DeleteRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DeleteRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::StartRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::StartRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::StopRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::StopRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::EnableRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::EnableRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DisableRospec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DisableRospecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetRospecs(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetRospecsResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::AddAccessspec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::AddAccessspecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DeleteAccessspec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DeleteAccessspecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::EnableAccessspec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::EnableAccessspecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DisableAccessspec(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::DisableAccessspecResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetAccessspecs(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetAccessspecsResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::ClientRequestOp(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::ClientRequestOpResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetReaderConfig(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetReaderConfigResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::SetReaderConfig(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::SetReaderConfigResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::CloseConnection(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::CloseConnectionResponse(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::GetReport(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::RoAccessReport(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::Keepalive(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::KeepaliveAck(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::ReaderEventNotification(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::EnableEventsAndReports(m) => m.encode(&mut buffer, msg_id)?,
        LlrpMessage::ErrorMessage(m) => m.encode(&mut buffer, msg_id)?,
    }
    
    // Write all bytes atomically
    writer.write_all(&buffer).await?;
    writer.flush().await?;
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_framing_complete_message() {
        // Create a simple message
        let get_caps = crate::GetReaderCapabilities {
            requested_data: crate::Getreadercapabilitiesrequesteddata::All.into(),
            custom: Vec::new(),
        };
        
        // Encode to buffer
        let mut buffer = Vec::new();
        get_caps.encode(&mut buffer, 123).unwrap();
        
        // Read back using framing
        let mut cursor = &buffer[..];
        let (msg, msg_id) = read_message(&mut cursor).await.unwrap();
        
        assert_eq!(msg_id, 123);
        assert!(matches!(msg, LlrpMessage::GetReaderCapabilities(_)));
    }
    
    #[tokio::test]
    async fn test_framing_rejects_invalid_length() {
        // Header with invalid length (less than 10)
        let bad_header = vec![0x04, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x01];
        
        let mut cursor = &bad_header[..];
        let result = read_message(&mut cursor).await;
        
        assert!(result.is_err());
    }
}

