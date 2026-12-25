//! Native QUIC transport (`quinn` + `rustls` + `rcgen` self-signed cert) for LCBP v0.1.
//!
//! Bidirectional stream wire protocol:
//! - Request:  `req_len (u32 BE) || payload`
//!   * `payload` may be UTF-8 JSON (`WsClientCommand`), an authenticated LCBP `ACTION_BIND`
//!     frame prefixed with `frame_seq (u32 BE)` (`Magic 0x4C, Version 0x01`), or plain UTF-8 intent text.
//! - Response: `frame_count (u32 BE) || [frame_seq (u32 BE) || frame_len (u32 BE) || lcbp_wire_bytes]*`
//!   where every `lcbp_wire_bytes` is a real, ChaCha20-Poly1305 authenticated LCBP v0.1 binary frame.

use std::net::SocketAddr;
use std::sync::Arc;

use lcbp_protocol::{decode_frame, LCBP_MAGIC, LCBP_VERSION};
use liquid_ai_router::EncodedLcbpFrame;
use quinn::{ClientConfig, Endpoint, ServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use crate::dto::WsClientCommand;
use crate::error::GatewayError;
use crate::state::AppState;

/// Canonical ALPN protocol identifier for Liquid Cards Binary Protocol over QUIC.
pub const LCBP_QUIC_ALPN: &[u8] = b"lcbp/0.1";

const MAX_QUIC_REQ_BYTES: usize = 64 * 1024;
const MAX_QUIC_FRAME_BYTES: usize = 512 * 1024;

/// Handle to a running Quinn QUIC server instance.
pub struct QuicServerHandle {
    pub local_addr: SocketAddr,
    pub cert_der: Vec<u8>,
    endpoint: Endpoint,
    task: JoinHandle<()>,
}

impl QuicServerHandle {
    /// Gracefully closes the QUIC endpoint and aborts the accept loop.
    pub fn shutdown(self) {
        self.endpoint.close(0u32.into(), b"gateway_shutdown");
        self.task.abort();
    }
}

#[allow(deprecated)]
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Generates a fresh self-signed X.509 certificate and builds a Quinn `ServerConfig`.
fn build_quic_server_config() -> Result<(ServerConfig, Vec<u8>), GatewayError> {
    let certified = rcgen::generate_simple_self_signed(vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "liquid-gateway.local".to_string(),
    ])
    .map_err(|e| GatewayError::Transport(format!("rcgen self-signed cert failed: {e}")))?;

    let cert_der = certified.cert.der().to_vec();
    let key_der = certified.key_pair.serialize_der();

    let cert_chain = vec![CertificateDer::from(cert_der.clone())];
    let private_key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der));

    let provider = ring_provider();
    let mut tls_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| GatewayError::Transport(format!("rustls TLS versions error: {e}")))?
        .with_no_client_auth()
        .with_single_cert(cert_chain, private_key)
        .map_err(|e| GatewayError::Transport(format!("rustls server cert config error: {e}")))?;

    tls_config.alpn_protocols = vec![LCBP_QUIC_ALPN.to_vec()];

    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls_config)
        .map_err(|e| GatewayError::Transport(format!("quinn crypto server config error: {e}")))?;

    let server_config = ServerConfig::with_crypto(Arc::new(quic_crypto));
    Ok((server_config, cert_der))
}

/// Spawns the native Quinn QUIC server bound to `bind_addr` (pass port `0` for OS-assigned ephemeral port).
pub fn spawn_quic_server(
    state: Arc<AppState>,
    bind_addr: SocketAddr,
) -> Result<QuicServerHandle, GatewayError> {
    let (server_config, cert_der) = build_quic_server_config()?;
    let endpoint = Endpoint::server(server_config, bind_addr)
        .map_err(|e| GatewayError::Transport(format!("failed to bind QUIC UDP {bind_addr}: {e}")))?;
    let local_addr = endpoint
        .local_addr()
        .map_err(|e| GatewayError::Transport(format!("failed to query QUIC local_addr: {e}")))?;

    info!(%local_addr, alpn = "lcbp/0.1", "liquid-gateway QUIC/LCBP server listening");

    let accept_endpoint = endpoint.clone();
    let task = tokio::spawn(async move {
        while let Some(incoming) = accept_endpoint.accept().await {
            let state_c = Arc::clone(&state);
            tokio::spawn(async move {
                match incoming.await {
                    Ok(conn) => {
                        debug!(remote = %conn.remote_address(), "QUIC connection established");
                        handle_quic_connection(conn, state_c).await;
                    }
                    Err(err) => {
                        warn!("QUIC incoming handshake failed: {err}");
                    }
                }
            });
        }
    });

    Ok(QuicServerHandle {
        local_addr,
        cert_der,
        endpoint,
        task,
    })
}

async fn handle_quic_connection(conn: quinn::Connection, state: Arc<AppState>) {
    loop {
        match conn.accept_bi().await {
            Ok((send, recv)) => {
                let state_c = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(err) = handle_quic_stream(send, recv, state_c).await {
                        warn!("QUIC stream error: {err}");
                    }
                });
            }
            Err(quinn::ConnectionError::ApplicationClosed(_))
            | Err(quinn::ConnectionError::LocallyClosed) => {
                break;
            }
            Err(err) => {
                debug!("QUIC connection ended: {err}");
                break;
            }
        }
    }
}

async fn handle_quic_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    state: Arc<AppState>,
) -> Result<(), GatewayError> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf)
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC read req len: {e}")))?;
    let req_len = u32::from_be_bytes(len_buf) as usize;
    if req_len == 0 || req_len > MAX_QUIC_REQ_BYTES {
        return Err(GatewayError::BadRequest(format!(
            "invalid QUIC payload length {req_len}"
        )));
    }

    let mut payload = vec![0u8; req_len];
    recv.read_exact(&mut payload)
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC read req payload: {e}")))?;

    let frames = dispatch_quic_payload(&state, &payload)?;

    let count = u32::try_from(frames.len())
        .map_err(|_| GatewayError::Internal("too many LCBP frames".to_string()))?;
    send.write_all(&count.to_be_bytes())
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC write count: {e}")))?;

    for frame in &frames {
        let frame_len = u32::try_from(frame.wire_bytes.len())
            .map_err(|_| GatewayError::Internal("LCBP frame exceeds u32".to_string()))?;
        send.write_all(&frame.frame_seq.to_be_bytes())
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC write frame_seq: {e}")))?;
        send.write_all(&frame_len.to_be_bytes())
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC write frame_len: {e}")))?;
        send.write_all(&frame.wire_bytes)
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC write wire bytes: {e}")))?;
    }

    send.finish()
        .map_err(|e| GatewayError::Transport(format!("QUIC finish stream: {e}")))?;
    Ok(())
}

fn dispatch_quic_payload(
    state: &AppState,
    payload: &[u8],
) -> Result<Vec<EncodedLcbpFrame>, GatewayError> {
    // Path A: Optional `seq(u32 BE) || LCBP v0.1 frame` (e.g. client-encrypted ACTION_BIND).
    if payload.len() >= 16 && payload[4] == LCBP_MAGIC && payload[5] == LCBP_VERSION {
        let frame_seq = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let decoded = decode_frame(state.router.lcbp_key(), frame_seq, &payload[4..])?;
        let text = std::str::from_utf8(&decoded.payload)
            .map_err(|e| GatewayError::BadRequest(format!("LCBP payload not UTF-8: {e}")))?;
        return dispatch_text_command(state, text);
    }

    // Path B: Direct UTF-8 JSON command (`WsClientCommand`) or raw telegraphic intent string.
    let text = std::str::from_utf8(payload)
        .map_err(|e| GatewayError::BadRequest(format!("QUIC payload must be UTF-8 or LCBP: {e}")))?;
    dispatch_text_command(state, text)
}

fn dispatch_text_command(
    state: &AppState,
    text: &str,
) -> Result<Vec<EncodedLcbpFrame>, GatewayError> {
    if let Ok(cmd) = serde_json::from_str::<WsClientCommand>(text) {
        match cmd {
            WsClientCommand::Intent { input, .. } => {
                let (res, _) = state.execute_intent(&input)?;
                Ok(res.lcbp_frames)
            }
            WsClientCommand::Vision { scene, image_note } => {
                let (res, _) = state.execute_vision(&scene, image_note.as_deref())?;
                Ok(res.frames)
            }
            WsClientCommand::Mutate {
                card_id,
                voice_command,
                current_card,
            } => {
                let (wire, _) = state.execute_mutate(card_id, &voice_command, current_card)?;
                Ok(vec![wire])
            }
            WsClientCommand::P2pChallenge {
                recipient_name,
                amount_minor,
                memo,
            } => {
                let (res, _) = state.create_p2p_challenge(crate::dto::P2pChallengeRequest {
                    recipient_name,
                    amount_minor,
                    memo,
                })?;
                Ok(res.lcbp_frames)
            }
            WsClientCommand::Ping => Ok(Vec::new()),
            _ => Err(GatewayError::BadRequest(
                "command is only supported over /ws/lcbp or /api/v1/*".to_string(),
            )),
        }
    } else {
        let (res, _) = state.execute_intent(text)?;
        Ok(res.lcbp_frames)
    }
}

/// Connects a verified QUIC client (pinning the server's self-signed DER certificate),
/// sends a length-prefixed request, and returns `(frame_seq, raw_lcbp_v01_wire_bytes)` tuples.
pub async fn quic_exchange_frames(
    server_addr: SocketAddr,
    server_cert_der: &[u8],
    request_payload: &[u8],
) -> Result<Vec<(u32, Vec<u8>)>, GatewayError> {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(CertificateDer::from(server_cert_der.to_vec()))
        .map_err(|e| GatewayError::Transport(format!("add root cert failed: {e}")))?;

    let provider = ring_provider();
    let mut client_tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| GatewayError::Transport(format!("client TLS versions error: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    client_tls.alpn_protocols = vec![LCBP_QUIC_ALPN.to_vec()];

    let quic_client = quinn::crypto::rustls::QuicClientConfig::try_from(client_tls)
        .map_err(|e| GatewayError::Transport(format!("quinn client crypto error: {e}")))?;

    let bind_client: SocketAddr = if server_addr.is_ipv4() {
        "127.0.0.1:0".parse().expect("valid ipv4 addr")
    } else {
        "[::1]:0".parse().expect("valid ipv6 addr")
    };

    let mut endpoint = Endpoint::client(bind_client)
        .map_err(|e| GatewayError::Transport(format!("QUIC client bind failed: {e}")))?;
    endpoint.set_default_client_config(ClientConfig::new(Arc::new(quic_client)));

    let conn = endpoint
        .connect(server_addr, "localhost")
        .map_err(|e| GatewayError::Transport(format!("QUIC connect init failed: {e}")))?
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC handshake failed: {e}")))?;

    let (mut send, mut recv) = conn
        .open_bi()
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC open_bi failed: {e}")))?;

    let req_len = u32::try_from(request_payload.len())
        .map_err(|_| GatewayError::BadRequest("request too large".to_string()))?;
    send.write_all(&req_len.to_be_bytes())
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC send req len: {e}")))?;
    send.write_all(request_payload)
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC send req payload: {e}")))?;
    send.finish()
        .map_err(|e| GatewayError::Transport(format!("QUIC client finish: {e}")))?;

    let mut count_buf = [0u8; 4];
    recv.read_exact(&mut count_buf)
        .await
        .map_err(|e| GatewayError::Transport(format!("QUIC read frame count: {e}")))?;
    let count = u32::from_be_bytes(count_buf) as usize;

    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        let mut seq_buf = [0u8; 4];
        let mut len_buf = [0u8; 4];
        recv.read_exact(&mut seq_buf)
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC read frame seq: {e}")))?;
        recv.read_exact(&mut len_buf)
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC read frame len: {e}")))?;

        let frame_seq = u32::from_be_bytes(seq_buf);
        let frame_len = u32::from_be_bytes(len_buf) as usize;
        if frame_len == 0 || frame_len > MAX_QUIC_FRAME_BYTES {
            return Err(GatewayError::Transport(format!(
                "invalid QUIC LCBP frame length {frame_len}"
            )));
        }

        let mut wire_bytes = vec![0u8; frame_len];
        recv.read_exact(&mut wire_bytes)
            .await
            .map_err(|e| GatewayError::Transport(format!("QUIC read frame bytes: {e}")))?;
        frames.push((frame_seq, wire_bytes));
    }

    conn.close(0u32.into(), b"done");
    endpoint.wait_idle().await;
    Ok(frames)
}
