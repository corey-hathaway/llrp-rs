//! Mock LLRP Reader for testing
//! 
//! Provides a lightweight LLRP reader implementation for validating
//! client behavior, message encoding/decoding, and connection handling.

mod templates;
mod responders;

pub use responders::{Responder, DefaultResponder, ErrorResponder};
pub use templates::simple_tag_report;

use llrp_rs::*;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use std::net::SocketAddr;
use std::sync::Arc;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Mock LLRP Reader for testing
pub struct MockLlrpReader {
    addr: SocketAddr,
    trigger_tx: mpsc::Sender<Trigger>,
    handle: JoinHandle<()>,
}

/// Commands to control the mock reader
#[allow(dead_code)]
pub enum Trigger {
    /// Send a message to the connected client
    Send(LlrpMessage),
    /// Disconnect the client
    Disconnect,
    /// Shutdown the server
    Shutdown,
}

impl MockLlrpReader {
    /// Start mock reader with default responder (success for all messages)
    pub async fn start() -> Result<Self> {
        Self::with_responder(DefaultResponder).await
    }
    
    /// Start mock reader with custom responder logic
    pub async fn with_responder<R: Responder + 'static>(
        responder: R,
    ) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        Self::with_listener(listener, responder).await
    }
    
    /// Start mock reader with a pre-bound listener (for testing reconnection)
    pub async fn with_listener<R: Responder + 'static>(
        listener: TcpListener,
        responder: R,
    ) -> Result<Self> {
        let addr = listener.local_addr()?;
        let (trigger_tx, trigger_rx) = mpsc::channel(32);
        
        let handle = tokio::spawn(async move {
            if let Err(e) = run_server(listener, trigger_rx, responder).await {
                eprintln!("Mock reader error: {}", e);
            }
        });
        
        Ok(Self {
            addr,
            trigger_tx,
            handle,
        })
    }
    
    /// Manually send a message to the connected client
    pub async fn send(&self, msg: LlrpMessage) -> Result<()> {
        self.trigger_tx.send(Trigger::Send(msg)).await?;
        Ok(())
    }
    
    /// Get the address for clients to connect to
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
    
    /// Gracefully shutdown the mock reader
    pub async fn shutdown(self) -> Result<()> {
        let _ = self.trigger_tx.send(Trigger::Shutdown).await;
        self.handle.await?;
        Ok(())
    }
}

/// Main server loop
async fn run_server<R: Responder>(
    listener: TcpListener,
    mut trigger_rx: mpsc::Receiver<Trigger>,
    responder: R,
) -> Result<()> {
    let responder = Arc::new(responder);
    
    // Accept one connection
    let (mut stream, client_addr) = listener.accept().await?;
    println!("Mock reader: Client connected from {}", client_addr);
    
    // Send connection handshake (spec requirement)
    let handshake = templates::connection_event();
    let mut buf = Vec::new();
    handshake.encode(&mut buf, 1)?;
    stream.write_all(&buf).await?;
    stream.flush().await?;
    
    // Handle connection
    handle_connection(stream, trigger_rx, responder).await?;
    
    Ok(())
}

/// Handle client connection (read messages, send responses, handle triggers)
async fn handle_connection<R: Responder>(
    mut stream: TcpStream,
    mut trigger_rx: mpsc::Receiver<Trigger>,
    responder: Arc<R>,
) -> Result<()> {
    let (mut reader, mut writer) = stream.split();
    
    loop {
        tokio::select! {
            // Read incoming messages from client
            result = read_message_async(&mut reader) => {
                match result {
                    Ok(Some((msg, request_msg_id))) => {
                        // Got a message, see if responder wants to reply
                        if let Some(response) = responder.respond(&msg) {
                            // Echo back the same message ID for correlation
                            send_message(&mut writer, response, request_msg_id).await?;
                        }
                    }
                    Ok(None) => {
                        // EOF - client disconnected
                        println!("Mock reader: Client disconnected");
                        break;
                    }
                    Err(e) => {
                        eprintln!("Mock reader: Error reading message: {}", e);
                        break;
                    }
                }
            }
            
            // Handle manual triggers
            Some(trigger) = trigger_rx.recv() => {
                match trigger {
                    Trigger::Send(msg) => {
                        // For manually triggered messages, use a new ID
                        send_message(&mut writer, msg, next_message_id()).await?;
                    }
                    Trigger::Disconnect => {
                        println!("Mock reader: Disconnecting client");
                        break;
                    }
                    Trigger::Shutdown => {
                        println!("Mock reader: Shutting down");
                        break;
                    }
                }
            }
        }
    }
    
    Ok(())
}

/// Read a single LLRP message from the stream
/// Returns (message, message_id) tuple
async fn read_message_async<R: AsyncReadExt + Unpin>(
    reader: &mut R,
) -> Result<Option<(LlrpMessage, u32)>> {
    // Read LLRP header (10 bytes for messages)
    let mut header = [0u8; 10];
    
    match reader.read_exact(&mut header).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Ok(None); // EOF
        }
        Err(e) => return Err(Box::new(e)),
    }
    
    // Extract message length from header (bytes 2-5)
    let length = u32::from_be_bytes([header[2], header[3], header[4], header[5]]) as usize;
    
    // Read rest of message
    let body_len = length.saturating_sub(10);
    let mut body = vec![0u8; body_len];
    if body_len > 0 {
        reader.read_exact(&mut body).await?;
    }
    
    // Combine header and body
    let mut full_message = header.to_vec();
    full_message.extend_from_slice(&body);
    
    // Decode using LlrpMessage::decode
    let mut cursor = std::io::Cursor::new(&full_message);
    let (msg, msg_id) = LlrpMessage::decode(&mut cursor)?;
    
    Ok(Some((msg, msg_id)))
}

/// Send an LLRP message to the client with specified message ID
async fn send_message<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    msg: LlrpMessage,
    msg_id: u32,
) -> Result<()> {
    let mut buf = Vec::new();
    
    // Encode based on message variant
    match msg {
        LlrpMessage::GetReaderCapabilitiesResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::SetReaderConfigResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::AddRospecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::EnableRospecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::StartRospecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::StopRospecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::DeleteRospecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::AddAccessspecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::EnableAccessspecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::DeleteAccessspecResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::RoAccessReport(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::Keepalive(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::KeepaliveAck(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::CloseConnectionResponse(m) => m.encode(&mut buf, msg_id)?,
        LlrpMessage::ReaderEventNotification(m) => m.encode(&mut buf, msg_id)?,
        _ => return Err("Unsupported message type for sending".into()),
    }
    
    writer.write_all(&buf).await?;
    writer.flush().await?;
    
    Ok(())
}

/// Simple message ID counter
fn next_message_id() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(1);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

