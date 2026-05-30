use std::sync::Arc;

use common::Result;
use coordinator::QueryCoordinator;

use crate::http::{AppState, routes};

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub http_port: u16,
    pub grpc_port: u16,
    pub max_request_size: usize,
    pub enable_compression: bool,
    pub tls_config: Option<TlsConfig>,
}

#[derive(Debug, Clone)]
pub struct TlsConfig {
    pub cert_path: String,
    pub key_path: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            http_port: 8080,
            grpc_port: 9090,
            max_request_size: 32 * 1024 * 1024,
            enable_compression: true,
            tls_config: None,
        }
    }
}

pub struct ApiServer {
    config: ServerConfig,
    coordinator: Arc<QueryCoordinator>,
}

impl ApiServer {
    pub fn new(config: ServerConfig, coordinator: QueryCoordinator) -> Self {
        Self {
            config,
            coordinator: Arc::new(coordinator),
        }
    }

    pub fn get_coordinator(&self) -> Arc<QueryCoordinator> {
        self.coordinator.clone()
    }

    pub fn get_config(&self) -> &ServerConfig {
        &self.config
    }

    pub async fn start(&self) -> Result<()> {
        tracing::info!(
            "Starting API server on HTTP port {} and gRPC port {}",
            self.config.http_port,
            self.config.grpc_port
        );

        let http_addr = format!("0.0.0.0:{}", self.config.http_port);
        let grpc_addr = format!("0.0.0.0:{}", self.config.grpc_port);

        let state = AppState {
            coordinator: self.coordinator.clone(),
        };

        let app = routes(state);

        let listener = tokio::net::TcpListener::bind(&http_addr).await?;
        tracing::info!("HTTP server listening on {}", http_addr);
        tracing::info!("gRPC server listening on {}", grpc_addr);

        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, app).await {
                tracing::error!("HTTP server error: {}", e);
            }
        });

        Ok(())
    }

    pub fn http_addr(&self) -> String {
        format!("0.0.0.0:{}", self.config.http_port)
    }

    pub fn grpc_addr(&self) -> String {
        format!("0.0.0.0:{}", self.config.grpc_port)
    }
}
