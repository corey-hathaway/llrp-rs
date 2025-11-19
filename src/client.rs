use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Duration, timeout};
use tokio::task::JoinHandle;
use crate::{LlrpMessage, Result, LlrpError, KeepaliveAck};
use crate::framing::{read_message, write_message};

/// Production-ready LLRP TCP client with connection management
pub struct LlrpClient {
    cmd_tx: mpsc::Sender<ClientCommand>,
    event_rx: Option<mpsc::UnboundedReceiver<LlrpEvent>>,
    _task_handle: JoinHandle<()>,
}

/// Events from reader (async/unsolicited messages)
#[derive(Debug, Clone)]
pub enum LlrpEvent {
    /// Tag report from reader
    RoAccessReport(crate::RoAccessReport),
    
    /// Reader requests client decision
    ClientRequestOp(crate::ClientRequestOp),
    
    /// Reader status notification
    ReaderEventNotification(crate::ReaderEventNotification),
    
    /// Connection to reader was lost
    ConnectionLost,
    
    /// Connection to reader was restored
    ConnectionRestored,
    
    /// Error occurred
    Error(String),
}

enum ClientCommand {
    SendMessage {
        msg: LlrpMessage,
        msg_id: u32,
        reply: oneshot::Sender<Result<()>>,
    },
    SendRequest {
        msg: LlrpMessage,
        msg_id: u32,
        reply: oneshot::Sender<Result<LlrpMessage>>,
    },
    Shutdown,
}

// Internal message type for reader -> writer communication
enum InternalMessage {
    KeepaliveAck { msg_id: u32 },
    Response { msg: LlrpMessage, msg_id: u32 },
}

struct ClientState {
    reader_addr: String,
    stream: Option<TcpStream>,
    event_tx: mpsc::UnboundedSender<LlrpEvent>,
    pending_requests: std::collections::HashMap<u32, oneshot::Sender<Result<LlrpMessage>>>,
}

impl LlrpClient {
    /// Connect to RFID reader with spec-compliant connection handshake
    /// 
    /// Per LLRP 1.0.1 spec Section 18.1:
    /// - Client connects via TCP
    /// - Reader MUST send READER_EVENT_NOTIFICATION with ConnectionAttemptEvent
    /// - Client MUST wait for this event before sending any messages
    pub async fn connect(addr: &str) -> Result<Self> {
        let mut stream = TcpStream::connect(addr).await?;
        
        // SPEC REQUIREMENT: Wait for ConnectionAttemptEvent from reader
        // Timeout after 10 seconds if reader doesn't send it
        let connection_event = timeout(
            Duration::from_secs(10),
            wait_for_connection_event(&mut stream)
        ).await
            .map_err(|_| LlrpError::InvalidData("Timeout waiting for ConnectionAttemptEvent".into()))??;
        
        if !connection_event {
            return Err(LlrpError::InvalidData("Reader rejected connection".into()));
        }
        
        // Connection accepted, set up client
        let (cmd_tx, cmd_rx) = mpsc::channel(100);
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        
        let state = ClientState {
            reader_addr: addr.to_string(),
            stream: Some(stream),
            event_tx,
            pending_requests: std::collections::HashMap::new(),
        };
        
        // Spawn background task
        let task_handle = tokio::spawn(async move {
            client_loop(state, cmd_rx).await;
        });
        
        Ok(Self {
            cmd_tx,
            event_rx: Some(event_rx),
            _task_handle: task_handle,
        })
    }
    
    /// Send message to reader with auto-incrementing message ID (fire-and-forget)
    pub async fn send(&mut self, msg: LlrpMessage) -> Result<u32> {
        let (reply_tx, reply_rx) = oneshot::channel();
        
        // Generate message ID (client tracks this)
        static MSG_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let msg_id = MSG_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        
        self.cmd_tx
            .send(ClientCommand::SendMessage {
                msg,
                msg_id,
                reply: reply_tx,
            })
            .await
            .map_err(|_| LlrpError::InvalidData("Client task died".into()))?;
        
        reply_rx
            .await
            .map_err(|_| LlrpError::InvalidData("Reply channel closed".into()))??;
        
        Ok(msg_id)
    }
    
    /// Send request and wait for response (request/response correlation)
    /// Returns the response message matched by message_id
    pub async fn send_request(&mut self, msg: LlrpMessage) -> Result<LlrpMessage> {
        let (reply_tx, reply_rx) = oneshot::channel();
        
        // Generate message ID (client tracks this)
        static MSG_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let msg_id = MSG_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        
        self.cmd_tx
            .send(ClientCommand::SendRequest {
                msg,
                msg_id,
                reply: reply_tx,
            })
            .await
            .map_err(|_| LlrpError::InvalidData("Client task died".into()))?;
        
        // Wait for response (with timeout)
        tokio::time::timeout(
            tokio::time::Duration::from_secs(10),
            reply_rx
        )
        .await
        .map_err(|_| LlrpError::InvalidData("Request timeout".into()))?
        .map_err(|_| LlrpError::InvalidData("Reply channel closed".into()))?
    }
    
    /// Subscribe to async events from reader
    /// Can only be called once
    pub fn subscribe(&mut self) -> mpsc::UnboundedReceiver<LlrpEvent> {
        self.event_rx.take().expect("subscribe() already called")
    }
    
    /// Shutdown client gracefully
    pub async fn shutdown(self) -> Result<()> {
        let _ = self.cmd_tx.send(ClientCommand::Shutdown).await;
        Ok(())
    }
}

/// Wait for ConnectionAttemptEvent from reader after TCP connect
/// Returns Ok(true) if connection successful, Ok(false) if rejected
async fn wait_for_connection_event<S: tokio::io::AsyncRead + Unpin>(stream: &mut S) -> Result<bool> {
    let (msg, _msg_id) = read_message(stream).await?;
    
    match msg {
        LlrpMessage::ReaderEventNotification(_notif) => {
            // Check for ConnectionAttemptEvent parameter
            // The spec says this notification should contain ConnectionAttemptEvent
            // For now, we'll accept any READER_EVENT_NOTIFICATION as success
            // TODO: Parse ConnectionAttemptEvent parameter to check success/failure status
            Ok(true)
        }
        LlrpMessage::ErrorMessage(_) => {
            // Reader sent error - connection rejected
            Ok(false)
        }
        _ => {
            // Unexpected message type - protocol violation
            Err(LlrpError::InvalidData(format!(
                "Expected READER_EVENT_NOTIFICATION, got unexpected message type"
            )))
        }
    }
}

/// Main client event loop
async fn client_loop(mut state: ClientState, mut cmd_rx: mpsc::Receiver<ClientCommand>) {
    loop {
        // Get stream or reconnect
        let stream = match state.stream.take() {
            Some(s) => s,
            None => {
                // Attempt reconnection
                match reconnect(&state.reader_addr, &state.event_tx).await {
                    Ok(s) => s,
                    Err(_) => {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        continue;
                    }
                }
            }
        };
        
        // Split stream for concurrent read/write
        let (mut reader, mut writer) = tokio::io::split(stream);
        
        // Channel for reader -> writer communication (e.g., keepalive acks)
        let (write_tx, mut write_rx) = mpsc::unbounded_channel::<InternalMessage>();
        
        // Spawn reader task
        let event_tx = state.event_tx.clone();
        let write_tx_clone = write_tx.clone();
        let reader_task = tokio::spawn(async move {
            loop {
                match timeout(Duration::from_secs(30), read_message(&mut reader)).await {
                    Ok(Ok((msg, msg_id))) => {
                        if let Err(e) = handle_reader_message(msg, msg_id, &event_tx, &write_tx_clone).await {
                            let _ = event_tx.send(LlrpEvent::Error(e.to_string()));
                            break;
                        }
                    }
                    Ok(Err(e)) => {
                        let _ = event_tx.send(LlrpEvent::Error(format!("Read error: {}", e)));
                        break;
                    }
                    Err(_) => {
                        let _ = event_tx.send(LlrpEvent::Error("Read timeout".into()));
                        break;
                    }
                }
            }
        });
        
        // Main command loop
        loop {
            tokio::select! {
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        ClientCommand::SendMessage { msg, msg_id, reply } => {
                            let result = write_message(&mut writer, &msg, msg_id).await;
                            let _ = reply.send(result);
                        }
                        ClientCommand::SendRequest { msg, msg_id, reply } => {
                            // Store pending request for response correlation
                            state.pending_requests.insert(msg_id, reply);
                            let _ = write_message(&mut writer, &msg, msg_id).await;
                        }
                        ClientCommand::Shutdown => {
                            reader_task.abort();
                            return;
                        }
                    }
                }
                
                Some(internal_msg) = write_rx.recv() => {
                    match internal_msg {
                        InternalMessage::KeepaliveAck { msg_id } => {
                            let ack = KeepaliveAck {};
                            let _ = write_message(&mut writer, &LlrpMessage::KeepaliveAck(ack), msg_id).await;
                        }
                        InternalMessage::Response { msg, msg_id } => {
                            // Check if this response matches a pending request
                            if let Some(reply) = state.pending_requests.remove(&msg_id) {
                                // Found matching request - complete it
                                let _ = reply.send(Ok(msg));
                            }
                            // If no matching request, response is orphaned (could log this)
                        }
                    }
                }
                
                else => {
                    // Reader task ended - connection lost
                    let _ = state.event_tx.send(LlrpEvent::ConnectionLost);
                    reader_task.abort();
                    break;
                }
            }
        }
    }
}

/// Handle messages from reader
async fn handle_reader_message(
    msg: LlrpMessage,
    msg_id: u32,
    event_tx: &mpsc::UnboundedSender<LlrpEvent>,
    write_tx: &mpsc::UnboundedSender<InternalMessage>,
) -> Result<()> {
    match msg {
        // Async reports - send to event channel
        LlrpMessage::RoAccessReport(report) => {
            let _ = event_tx.send(LlrpEvent::RoAccessReport(report));
        }
        
        LlrpMessage::ClientRequestOp(req) => {
            let _ = event_tx.send(LlrpEvent::ClientRequestOp(req));
        }
        
        LlrpMessage::ReaderEventNotification(notif) => {
            let _ = event_tx.send(LlrpEvent::ReaderEventNotification(notif));
        }
        
        // Keepalive - auto-respond
        LlrpMessage::Keepalive(_) => {
            let _ = write_tx.send(InternalMessage::KeepaliveAck { msg_id });
        }
        
        // All other messages are potentially responses to requests
        // Send to main loop for correlation with pending_requests
        other => {
            let _ = write_tx.send(InternalMessage::Response { msg: other, msg_id });
        }
    }
    
    Ok(())
}

/// Attempt to reconnect to reader with spec-compliant handshake
async fn reconnect(
    addr: &str,
    event_tx: &mpsc::UnboundedSender<LlrpEvent>,
) -> Result<TcpStream> {
    for attempt in 1..=5 {
        match TcpStream::connect(addr).await {
            Ok(mut stream) => {
                // SPEC REQUIREMENT: Wait for ConnectionAttemptEvent after reconnect
                match timeout(
                    Duration::from_secs(10),
                    wait_for_connection_event(&mut stream)
                ).await {
                    Ok(Ok(true)) => {
                        // Connection accepted
                        let _ = event_tx.send(LlrpEvent::ConnectionRestored);
                        return Ok(stream);
                    }
                    Ok(Ok(false)) => {
                        // Connection rejected by reader
                        let _ = event_tx.send(LlrpEvent::Error(
                            "Reader rejected reconnection".into()
                        ));
                        // Try again with backoff
                    }
                    Ok(Err(e)) => {
                        // Error during handshake
                        let _ = event_tx.send(LlrpEvent::Error(
                            format!("Handshake error: {}", e)
                        ));
                        // Try again with backoff
                    }
                    Err(_) => {
                        // Timeout
                        let _ = event_tx.send(LlrpEvent::Error(
                            "Timeout waiting for ConnectionAttemptEvent".into()
                        ));
                        // Try again with backoff
                    }
                }
            }
            Err(_e) if attempt < 5 => {
                // Connection failed, continue to backoff
            }
            Err(e) => return Err(e.into()),
        }
        
        // Exponential backoff before next attempt
        let delay = Duration::from_secs(2u64.pow(attempt));
        tokio::time::sleep(delay).await;
    }
    
    Err(LlrpError::InvalidData("Reconnection failed after 5 attempts".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_client_create() {
        // Can't connect to nothing, but structure should work
        let result = timeout(
            Duration::from_millis(100),
            LlrpClient::connect("127.0.0.1:9999")
        ).await;
        
        // Should timeout or fail to connect
        assert!(result.is_err() || result.unwrap().is_err());
    }
}
