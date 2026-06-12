use hyper::{Body, Request, Response};
use std::convert::Infallible;
use tokio::net::TcpStream;

pub async fn handle_connect(req: Request<Body>) -> Result<Response<Body>, Infallible> {
    let host_port = match req.uri().authority() {
        Some(auth) => auth.as_str().to_string(),
        None => {
            tracing::error!("CONNECT request missing target host:port");
            return Ok(Response::builder()
                .status(400)
                .body(Body::from("Bad Request: Missing CONNECT target authority"))
                .unwrap());
        }
    };

    tracing::info!("Received CONNECT request for target: {}", host_port);

    // Upgrade connection in background
    tokio::task::spawn(async move {
        match hyper::upgrade::on(req).await {
            Ok(upgraded) => {
                tracing::info!("Connection upgraded successfully for tunnel to {}", host_port);
                
                // Connect to upstream target
                match TcpStream::connect(&host_port).await {
                    Ok(mut upstream) => {
                        tracing::info!("Established upstream TCP connection to {}", host_port);
                        let mut upgraded = upgraded;
                        
                        // Bidirectional copy
                        match tokio::io::copy_bidirectional(&mut upgraded, &mut upstream).await {
                            Ok((to_upstream, to_client)) => {
                                tracing::info!(
                                    "Tunnel to {} closed gracefully. Bytes sent: {}, received: {}",
                                    host_port, to_upstream, to_client
                                );
                            }
                            Err(e) => {
                                tracing::warn!("Error copying bytes in tunnel to {}: {}", host_port, e);
                            }
                        }
                    }
                    Err(e) => {
                        tracing::error!("Failed to connect to upstream {}: {}", host_port, e);
                    }
                }
            }
            Err(e) => {
                tracing::error!("Failed to upgrade connection for CONNECT tunnel: {}", e);
            }
        }
    });

    // Respond 200 Connection Established to client
    Ok(Response::builder()
        .status(200)
        .body(Body::empty())
        .unwrap())
}
