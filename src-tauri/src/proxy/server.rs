use hyper::{Body, Request, Response, Server};
use hyper::service::{make_service_fn, service_fn};
use std::convert::Infallible;
use std::net::SocketAddr;
use anyhow::Result;
use crate::optimizer::CacheManager;
use std::sync::Arc;

pub struct ProxyServer {
    port: u16,
    cache: Arc<CacheManager>,
}

impl ProxyServer {
    pub fn new(port: u16, cache: Arc<CacheManager>) -> Self {
        Self { port, cache }
    }

    pub async fn start(&self) -> Result<()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        
        let cache = self.cache.clone();
        let make_svc = make_service_fn(move |_conn| {
            let cache = cache.clone();
            async move {
                Ok::<_, Infallible>(service_fn(move |req| {
                    let cache = cache.clone();
                    async move {
                        handle_request(req, cache).await
                    }
                }))
            }
        });

        let server = Server::bind(&addr).serve(make_svc);
        
        tracing::info!("Proxy server listening on {}", addr);
        
        server.await?;
        Ok(())
    }
}

fn extract_cache_key(body: &[u8]) -> Option<(String, String)> {
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(body) {
        let model = val.get("model")?.as_str()?.to_string();
        
        // Try messages first (OpenAI / Anthropic standard chat completion)
        if let Some(messages) = val.get("messages") {
            let prompt_key = serde_json::to_string(messages).ok()?;
            return Some((prompt_key, model));
        }
        
        // Try prompt (OpenAI old completion / Anthropic old prompt)
        if let Some(prompt) = val.get("prompt") {
            let prompt_key = if prompt.is_string() {
                prompt.as_str()?.to_string()
            } else {
                serde_json::to_string(prompt).ok()?
            };
            return Some((prompt_key, model));
        }
        
        // Try contents (Google Gemini API)
        if let Some(contents) = val.get("contents") {
            let prompt_key = serde_json::to_string(contents).ok()?;
            return Some((prompt_key, model));
        }
    }
    None
}

async fn handle_request(req: Request<Body>, cache: Arc<CacheManager>) -> Result<Response<Body>, Infallible> {
    let uri = req.uri().clone();
    let method = req.method().clone();
    let uri_str = uri.to_string();
    
    tracing::info!("Proxy request: {} {}", method, uri_str);
    
    let client = reqwest::Client::new();
    
    if method == hyper::Method::POST {
        let (parts, body) = req.into_parts();
        
        // Read body bytes
        let body_bytes = match hyper::body::to_bytes(body).await {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::error!("Failed to read request body: {}", e);
                return Ok(Response::builder()
                    .status(500)
                    .body(Body::from("Failed to read body"))
                    .unwrap());
            }
        };
        
        // Try to extract cache key
        if let Some((prompt, model)) = extract_cache_key(&body_bytes) {
            match cache.get(&prompt, &model).await {
                Ok(Some(entry)) => {
                    tracing::info!("Cache HIT for prompt ({}...)", &prompt[..30.min(prompt.len())]);
                    return Ok(Response::builder()
                        .status(200)
                        .header("content-type", "application/json")
                        .body(Body::from(entry.response))
                        .unwrap());
                }
                Ok(None) => {
                    tracing::info!("Cache MISS for prompt ({}...) forwarding request", &prompt[..30.min(prompt.len())]);
                    
                    // Build forward request
                    let mut req_builder = client.request(parts.method.clone(), &uri_str);
                    for (key, value) in &parts.headers {
                        req_builder = req_builder.header(key, value);
                    }
                    
                    let forward_req = match req_builder.body(body_bytes.clone()).build() {
                        Ok(r) => r,
                        Err(e) => {
                            tracing::error!("Failed to build forwarding request: {}", e);
                            return Ok(Response::builder()
                                .status(400)
                                .body(Body::from(format!("Bad request: {}", e)))
                                .unwrap());
                        }
                    };
                    
                    match client.execute(forward_req).await {
                        Ok(resp) => {
                            let status = resp.status();
                            let mut response_builder = Response::builder().status(status.as_u16());
                            for (key, value) in resp.headers() {
                                response_builder = response_builder.header(key, value);
                            }
                            
                            let resp_bytes = resp.bytes().await.unwrap_or_default();
                            
                            if status.is_success() {
                                if let Ok(resp_str) = std::str::from_utf8(&resp_bytes) {
                                    let provider = if uri_str.contains("openai.com") {
                                        "openai"
                                    } else if uri_str.contains("anthropic.com") {
                                        "anthropic"
                                    } else if uri_str.contains("googleapis.com") {
                                        "google"
                                    } else {
                                        "unknown"
                                    };
                                    
                                    if let Err(e) = cache.put(&prompt, resp_str, &model, provider, 0).await {
                                        tracing::error!("Failed to put in cache: {}", e);
                                    }
                                }
                            }
                            
                            return Ok(response_builder.body(Body::from(resp_bytes)).unwrap_or_else(|e| {
                                tracing::error!("Failed to build response: {}", e);
                                Response::new(Body::from("Response build error"))
                            }));
                        }
                        Err(e) => {
                            tracing::error!("Forward error: {}", e);
                            return Ok(Response::builder()
                                .status(502)
                                .body(Body::from(format!("Gateway error: {}", e)))
                                .unwrap());
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Cache fetch error: {}", e);
                }
            }
        }
        
        // If POST but not cacheable JSON, rebuild request and forward normally
        let mut req_builder = client.request(parts.method.clone(), &uri_str);
        for (key, value) in &parts.headers {
            req_builder = req_builder.header(key, value);
        }
        let forward_req = req_builder.body(body_bytes).build().unwrap();
        match client.execute(forward_req).await {
            Ok(resp) => {
                let status = resp.status();
                let mut response_builder = Response::builder().status(status.as_u16());
                for (key, value) in resp.headers() {
                    response_builder = response_builder.header(key, value);
                }
                let body = resp.bytes().await.unwrap_or_default();
                return Ok(response_builder.body(Body::from(body)).unwrap_or_else(|e| {
                    Response::new(Body::from(format!("Response build error: {}", e)))
                }));
            }
            Err(e) => {
                return Ok(Response::builder().status(502).body(Body::from(format!("Gateway error: {}", e))).unwrap());
            }
        }
    }
    
    // Normal forwarding for non-POST
    let mut req_builder = client.request(method, &uri_str);
    for (key, value) in req.headers() {
        req_builder = req_builder.header(key, value);
    }
    let body_bytes = hyper::body::to_bytes(req.into_body()).await.unwrap_or_default();
    let forward_req = req_builder.body(body_bytes).build().unwrap();
    match client.execute(forward_req).await {
        Ok(resp) => {
            let status = resp.status();
            let mut response_builder = Response::builder().status(status.as_u16());
            for (key, value) in resp.headers() {
                response_builder = response_builder.header(key, value);
            }
            let body = resp.bytes().await.unwrap_or_default();
            Ok(response_builder.body(Body::from(body)).unwrap_or_else(|e| {
                Response::new(Body::from(format!("Response build error: {}", e)))
            }))
        }
        Err(e) => {
            Ok(Response::builder().status(502).body(Body::from(format!("Gateway error: {}", e))).unwrap())
        }
    }
}
