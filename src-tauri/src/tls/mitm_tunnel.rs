use anyhow::Result;
use rustls::ServerConfig;
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio_rustls::{server::TlsStream, TlsAcceptor};

use super::cert_resolver::CertResolver;

pub struct MitmAcceptor {
    acceptor: TlsAcceptor,
}

impl MitmAcceptor {
    pub fn new(resolver: Arc<CertResolver>) -> Result<Self> {
        let config = ServerConfig::builder()
            .with_safe_defaults()
            .with_no_client_auth()
            .with_cert_resolver(resolver);

        Ok(Self {
            acceptor: TlsAcceptor::from(Arc::new(config)),
        })
    }

    pub async fn accept(&self, stream: TcpStream) -> Result<TlsStream<TcpStream>> {
        let tls_stream = self.acceptor.accept(stream).await?;
        Ok(tls_stream)
    }
}

