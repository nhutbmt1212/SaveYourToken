use hyper::{Body, Request, Response, Server};
use hyper::service::{make_service_fn, service_fn};
use std::convert::Infallible;
use std::net::SocketAddr;
use anyhow::Result;

pub struct ProxyServer {
    port: u16,
}

impl ProxyServer {
    pub fn new(port: u16) -> Self {
        Self { port }
    }

    pub async fn start(&self) -> Result<()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        
        let make_svc = make_service_fn(|_conn| async {
            Ok::<_, Infallible>(service_fn(handle_request))
        });

        let server = Server::bind(&addr).serve(make_svc);
        
        tracing::info!("Proxy server listening on {}", addr);
        
        server.await?;
        Ok(())
    }
}

async fn handle_request(req: Request<Body>) -> Result<Response<Body>, Infallible> {
    let uri = req.uri().clone();
    let method = req.method().clone();
    let uri_str = uri.to_string();
    
    tracing::info!("Forwarding {} {}", method, uri_str);
    
    let client = reqwest::Client::new();
    
    // Build forwarding request
    let mut req_builder = client.request(method, &uri_str);
    for (key, value) in req.headers() {
        req_builder = req_builder.header(key, value);
    }
    
    // Convert body
    let hyper_body = req.into_body();
    let body_bytes = match hyper::body::to_bytes(hyper_body).await {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!("Failed to read request body: {}", e);
            return Ok(Response::builder()
                .status(500)
                .body(Body::from("Failed to read body"))
                .unwrap());
        }
    };
    
    let forward_req = match req_builder.body(body_bytes).build() {
        Ok(r) => r,
        Err(e) => {
            tracing::error!("Failed to build forwarding request: {}", e);
            return Ok(Response::builder()
                .status(400)
                .body(Body::from(format!("Bad request: {}", e)))
                .unwrap());
        }
    };
    
    // Forward request
    match client.execute(forward_req).await {
        Ok(resp) => {
            let status = resp.status();
            
            // Build response headers
            let mut response_builder = Response::builder().status(status.as_u16());
            for (key, value) in resp.headers() {
                response_builder = response_builder.header(key, value);
            }
            
            let body = resp.bytes().await.unwrap_or_default();
            Ok(response_builder.body(Body::from(body)).unwrap_or_else(|e| {
                tracing::error!("Failed to build response: {}", e);
                Response::new(Body::from("Response build error"))
            }))
        }
        Err(e) => {
            tracing::error!("Forward error: {}", e);
            Ok(Response::builder()
                .status(502)
                .body(Body::from(format!("Gateway error: {}", e)))
                .unwrap())
        }
    }
}
