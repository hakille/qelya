use std::net::SocketAddr;
use std::sync::Arc;

use liquid_gateway::{build_http_router, spawn_quic_server, AppState, GatewayConfig};
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install ring crypto provider for rustls/quinn.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("liquid_gateway=info,tower_http=info")),
        )
        .init();

    let config = GatewayConfig::from_env();
    let http_addr: SocketAddr = format!("{}:{}", config.bind_host, config.http_port).parse()?;
    let quic_addr: SocketAddr = format!("{}:{}", config.bind_host, config.quic_port).parse()?;

    let state = Arc::new(AppState::new_demo(config)?);

    // Launch native QUIC/LCBP v0.1 server.
    let quic_handle = spawn_quic_server(Arc::clone(&state), quic_addr)?;

    // Launch Axum HTTP REST + Binary WebSocket server.
    let router = build_http_router(Arc::clone(&state));
    let listener = tokio::net::TcpListener::bind(http_addr).await?;
    let bound_http = listener.local_addr()?;

    info!(
        http = %bound_http,
        quic = %quic_handle.local_addr,
        device_pubkey = %state.device_pubkey_hex(),
        "Qelya Edge Gateway online (Dual-Stack HTTP/WS + QUIC/LCBP v0.1)"
    );

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    quic_handle.shutdown();
    info!("liquid-gateway stopped cleanly");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
