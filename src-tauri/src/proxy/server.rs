use hyper::{Body, Request, Response, Server};
use hyper::service::{make_service_fn, service_fn};
use std::convert::Infallible;
use std::net::SocketAddr;
use anyhow::Result;
use crate::optimizer::CacheManager;
use crate::storage::RequestLog;
use crate::providers::{ProviderAdapter, GoogleAdapter, OpenAiAdapter, AnthropicAdapter};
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

fn now_unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

async fn handle_request(req: Request<Body>, cache: Arc<CacheManager>) -> Result<Response<Body>, Infallible> {
    // Handle CONNECT requests first (for HTTPS tunneling)
    if req.method() == hyper::Method::CONNECT {
        return super::tunnel::handle_connect(req).await;
    }
    
    let path = req.uri().path().to_string();
    let query = req.uri().query().unwrap_or("").to_string();
    let host_header = req.headers().get("host").and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
    
    // Determine provider type and select adapter
    let (provider_name, target_base_url, adapter): (&str, &str, Box<dyn ProviderAdapter>) = 
        if path.contains("/v1beta/") || path.contains("/v1/models") || host_header.contains("googleapis.com") {
            ("google", "https://generativelanguage.googleapis.com", Box::new(GoogleAdapter))
        } else if path.contains("/v1/chat/completions") || host_header.contains("openai.com") {
            ("openai", "https://api.openai.com", Box::new(OpenAiAdapter))
        } else if path.contains("/v1/messages") || host_header.contains("anthropic.com") {
            ("anthropic", "https://api.anthropic.com", Box::new(AnthropicAdapter))
        } else {
            tracing::warn!("Unknown provider for path: {}, host: {}", path, host_header);
            return Ok(Response::builder()
                .status(400)
                .body(Body::from("Unsupported proxy target. Supported: Google Gemini, OpenAI, Anthropic Claude."))
                .unwrap());
        };
    
    // Build target URL
    let target_url = if query.is_empty() {
        format!("{}{}", target_base_url, path)
    } else {
        format!("{}{}?{}", target_base_url, path, query)
    };
    
    let client = reqwest::Client::new();

    
    if req.method() == hyper::Method::POST {
        let (parts, body) = req.into_parts();
        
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
        
        // Parse request to extract prompt and model
        let (prompt, model) = match adapter.parse_request(&path, &body_bytes) {
            Ok(res) => res,
            Err(e) => {
                tracing::warn!("Adapter parse request failed: {}. Forwarding raw request.", e);
                // Fallback: forward raw request
                return forward_request(parts, body_bytes, &target_url, &client).await;
            }
        };
        
        // Check cache
        match cache.get(&prompt, &model).await {
            Ok(Some(entry)) => {
                tracing::info!("Cache HIT for model {} (prompt: {}...)", model, &prompt[..30.min(prompt.len())]);
                
                // Log cache hit
                let log = RequestLog {
                    id: 0,
                    timestamp: now_unix_seconds(),
                    provider: provider_name.to_string(),
                    model: model.clone(),
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    cache_hit: true,
                    cost: 0.0,
                    cost_saved: entry.cost_saved,
                };
                
                if let Err(e) = cache.log_request(&log).await {
                    tracing::error!("Failed to log cache hit: {}", e);
                }
                
                return Ok(Response::builder()
                    .status(200)
                    .header("content-type", "application/json")
                    .body(Body::from(entry.response))
                    .unwrap());
            }
            Ok(None) => {
                tracing::info!("Cache MISS for model {} (prompt: {}...). Forwarding request.", model, &prompt[..30.min(prompt.len())]);
                
                // Forward to upstream API
                let mut req_builder = client.request(parts.method.clone(), &target_url);
                for (key, value) in &parts.headers {
                    if key != hyper::header::HOST {
                        req_builder = req_builder.header(key, value);
                    }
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
                        let resp_bytes = resp.bytes().await.unwrap_or_default();
                        
                        if status.is_success() {
                            // Parse response to extract usage stats
                            if let Ok(resp_str) = std::str::from_utf8(&resp_bytes) {
                                match adapter.parse_response(&resp_bytes) {
                                    Ok((_response_text, usage)) => {
                                        // Recalculate cost with actual model
                                        let cost = adapter.calculate_cost(&model, usage.prompt_tokens, usage.completion_tokens);
                                        
                                        // Log request
                                        let log = RequestLog {
                                            id: 0,
                                            timestamp: now_unix_seconds(),
                                            provider: provider_name.to_string(),
                                            model: model.clone(),
                                            prompt_tokens: usage.prompt_tokens,
                                            completion_tokens: usage.completion_tokens,
                                            cache_hit: false,
                                            cost,
                                            cost_saved: 0.0,
                                        };
                                        
                                        if let Err(e) = cache.log_request(&log).await {
                                            tracing::error!("Failed to log request: {}", e);
                                        }
                                        
                                        // Store in cache
                                        let tokens_saved = usage.prompt_tokens + usage.completion_tokens;
                                        if let Err(e) = cache.put(&prompt, resp_str, &model, provider_name, tokens_saved).await {
                                            tracing::error!("Failed to cache response: {}", e);
                                        }
                                    }
                                    Err(e) => {
                                        tracing::warn!("Failed to parse response for caching: {}", e);
                                    }
                                }
                            }
                        }
                        
                        let mut response_builder = Response::builder().status(status.as_u16());
                        response_builder = response_builder.header("content-type", "application/json");
                        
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
                tracing::error!("Cache check error: {}", e);
                // Fall through to forward request
            }
        }
    }
    
    // Non-POST or fallback: forward normally
    return Ok(Response::builder()
        .status(400)
        .body(Body::from("Only POST requests are supported"))
        .unwrap());
}

async fn forward_request(
    parts: hyper::http::request::Parts,
    body_bytes: hyper::body::Bytes,
    target_url: &str,
    client: &reqwest::Client
) -> Result<Response<Body>, Infallible> {
    let mut req_builder = client.request(parts.method.clone(), target_url);
    
    for (key, value) in &parts.headers {
        if key != hyper::header::HOST {
            req_builder = req_builder.header(key, value);
        }
    }
    
    match req_builder.body(body_bytes).build() {
        Ok(forward_req) => {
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
        Err(e) => {
            Ok(Response::builder().status(400).body(Body::from(format!("Bad request: {}", e))).unwrap())
        }
    }
}
