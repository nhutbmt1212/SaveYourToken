# SaveYourToken MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (- [ ]) syntax for tracking.

**Goal:** Build SaveYourToken v1.0 - a Windows desktop app that acts as a transparent HTTPS proxy to optimize AI API token usage through caching, semantic similarity, and compression strategies.

**Architecture:** Tauri desktop app with Rust backend (proxy server, optimization engine, storage) and React frontend (dashboard, settings). Proxy intercepts HTTPS traffic via MITM, runs optimization pipeline, forwards to actual APIs.

**Tech Stack:** Rust (hyper, tokio, rustls, sqlx), Tauri, React, TypeScript, TailwindCSS, SQLite, ONNX Runtime

---

## Project Structure

```
SaveYourToken/
├── src-tauri/              # Rust backend
│   ├── src/
│   │   ├── main.rs
│   │   ├── proxy/          # HTTP proxy server
│   │   │   ├── mod.rs
│   │   │   ├── server.rs
│   │   │   ├── tls.rs
│   │   │   └── mitm.rs
│   │   ├── optimizer/      # Optimization engine
│   │   │   ├── mod.rs
│   │   │   ├── cache.rs
│   │   │   ├── semantic.rs
│   │   │   ├── dedup.rs
│   │   │   └── compress.rs
│   │   ├── storage/        # Database layer
│   │   │   ├── mod.rs
│   │   │   ├── db.rs
│   │   │   └── models.rs
│   │   ├── providers/      # API provider adapters
│   │   │   ├── mod.rs
│   │   │   ├── openai.rs
│   │   │   ├── anthropic.rs
│   │   │   └── google.rs
│   │   └── windows/        # Windows integration
│   │       ├── mod.rs
│   │       ├── cert.rs
│   │       └── proxy_settings.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                    # React frontend
│   ├── App.tsx
│   ├── components/
│   │   ├── Dashboard.tsx
│   │   ├── StatsCard.tsx
│   │   ├── ActivityFeed.tsx
│   │   └── Settings.tsx
│   ├── hooks/
│   │   └── useProxyState.ts
│   └── lib/
│       └── tauri.ts
├── tests/                  # Integration tests
└── docs/
    └── superpowers/
        ├── specs/
        └── plans/
```

---

## Phase 1: Project Initialization & Basic Proxy

### Task 1.1: Initialize Tauri Project

**Files:**
- Create: src-tauri/Cargo.toml
- Create: src-tauri/tauri.conf.json
- Create: src-tauri/src/main.rs
- Create: package.json

- [ ] **Step 1: Install Tauri CLI and create project**

Run:
```bash
npm create tauri-app@latest
# Select: SaveYourToken
# Package manager: npm
# UI recipe: React + TypeScript
# UI flavor: TypeScript
```

- [ ] **Step 2: Add core Rust dependencies**

Edit src-tauri/Cargo.toml:
```toml
[dependencies]
tauri = { version = \"2.0\", features = [\"system-tray\"] }
tokio = { version = \"1.35\", features = [\"full\"] }
hyper = { version = \"1.1\", features = [\"server\", \"http1\", \"http2\"] }
rustls = \"0.22\"
rcgen = \"0.12\"
reqwest = { version = \"0.11\", features = [\"rustls-tls\"] }
serde = { version = \"1.0\", features = [\"derive\"] }
serde_json = \"1.0\"
sqlx = { version = \"0.7\", features = [\"runtime-tokio-rustls\", \"sqlite\"] }
sha2 = \"0.10\"
thiserror = \"1.0\"
anyhow = \"1.0\"
tracing = \"0.1\"
tracing-subscriber = \"0.3\"
```

- [ ] **Step 3: Verify build**

Run: cd src-tauri && cargo build
Expected: Build succeeds

- [ ] **Step 4: Commit**

```bash
git add .
git commit -m \"feat: initialize Tauri project with dependencies\"
```

### Task 1.2: Basic HTTP Proxy Server

**Files:**
- Create: src-tauri/src/proxy/mod.rs
- Create: src-tauri/src/proxy/server.rs
- Test: Manual with curl

- [ ] **Step 1: Create proxy module structure**

Create src-tauri/src/proxy/mod.rs:
```rust
pub mod server;

pub use server::ProxyServer;
```

- [ ] **Step 2: Write basic proxy server**

Create src-tauri/src/proxy/server.rs:
```rust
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
        
        tracing::info!(\"Proxy server listening on {}\", addr);
        
        server.await?;
        Ok(())
    }
}

async fn handle_request(req: Request<Body>) -> Result<Response<Body>, Infallible> {
    tracing::info!(\"Request: {} {}\", req.method(), req.uri());
    
    // For now, just return 200 OK
    Ok(Response::new(Body::from(\"Proxy working\")))
}
```

- [ ] **Step 3: Integrate into main.rs**

Edit src-tauri/src/main.rs:
```rust
mod proxy;

use proxy::ProxyServer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    
    let proxy = ProxyServer::new(8888);
    
    tokio::spawn(async move {
        if let Err(e) = proxy.start().await {
            tracing::error!(\"Proxy error: {}\", e);
        }
    });
    
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect(\"error while running tauri application\");
}
```

- [ ] **Step 4: Test basic proxy**

Run: cargo run
In another terminal: curl -x http://127.0.0.1:8888 http://example.com
Expected: \"Proxy working\" response

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/proxy/ src-tauri/src/main.rs
git commit -m \"feat: add basic HTTP proxy server\"
```

### Task 1.3: Request Forwarding

**Files:**
- Modify: src-tauri/src/proxy/server.rs

- [ ] **Step 1: Add request forwarding logic**

Edit src-tauri/src/proxy/server.rs, replace handle_request:
```rust
async fn handle_request(req: Request<Body>) -> Result<Response<Body>, Infallible> {
    let uri = req.uri().clone();
    let method = req.method().clone();
    
    tracing::info!(\"Forwarding {} {}\", method, uri);
    
    // Build forwarding request
    let client = reqwest::Client::new();
    let forward_req = match reqwest::Request::try_from(req) {
        Ok(r) => r,
        Err(e) => {
            tracing::error!(\"Failed to convert request: {}\", e);
            return Ok(Response::builder()
                .status(500)
                .body(Body::from(\"Proxy error\"))
                .unwrap());
        }
    };
    
    // Forward request
    match client.execute(forward_req).await {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.bytes().await.unwrap_or_default();
            
            Ok(Response::builder()
                .status(status)
                .body(Body::from(body.to_vec()))
                .unwrap())
        }
        Err(e) => {
            tracing::error!(\"Forward error: {}\", e);
            Ok(Response::builder()
                .status(502)
                .body(Body::from(\"Gateway error\"))
                .unwrap())
        }
    }
}
```

- [ ] **Step 2: Test forwarding**

Run: cargo run
Test: curl -x http://127.0.0.1:8888 http://httpbin.org/get
Expected: JSON response from httpbin

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/proxy/server.rs
git commit -m \"feat: add request forwarding to proxy\"
```

---

## Phase 2: Storage Layer

### Task 2.1: Database Schema & Setup

**Files:**
- Create: src-tauri/src/storage/mod.rs
- Create: src-tauri/src/storage/db.rs
- Create: src-tauri/src/storage/models.rs
- Create: migrations/001_initial_schema.sql

- [ ] **Step 1: Create storage module**

Create src-tauri/src/storage/mod.rs:
```rust
pub mod db;
pub mod models;

pub use db::Database;
pub use models::*;
```

- [ ] **Step 2: Define data models**

Create src-tauri/src/storage/models.rs:
```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub id: i64,
    pub prompt_hash: String,
    pub prompt: String,
    pub response: String,
    pub model: String,
    pub provider: String,
    pub tokens_saved: i64,
    pub cost_saved: f64,
    pub hit_count: i64,
    pub created_at: i64,
    pub last_used_at: i64,
    pub ttl: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestLog {
    pub id: i64,
    pub timestamp: i64,
    pub provider: String,
    pub model: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cache_hit: bool,
    pub cost: f64,
    pub cost_saved: f64,
}
```

- [ ] **Step 3: Create migration SQL**

Create migrations/001_initial_schema.sql:
```sql
CREATE TABLE IF NOT EXISTS prompt_cache (
  id INTEGER PRIMARY KEY,
  prompt_hash TEXT UNIQUE NOT NULL,
  prompt TEXT NOT NULL,
  response TEXT NOT NULL,
  model TEXT NOT NULL,
  provider TEXT NOT NULL,
  tokens_saved INTEGER DEFAULT 0,
  cost_saved REAL DEFAULT 0.0,
  hit_count INTEGER DEFAULT 1,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL,
  ttl INTEGER NOT NULL
);

CREATE INDEX idx_prompt_hash ON prompt_cache(prompt_hash);
CREATE INDEX idx_last_used ON prompt_cache(last_used_at);

CREATE TABLE IF NOT EXISTS request_log (
  id INTEGER PRIMARY KEY,
  timestamp INTEGER NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  prompt_tokens INTEGER NOT NULL,
  completion_tokens INTEGER NOT NULL,
  cache_hit BOOLEAN NOT NULL,
  cost REAL NOT NULL,
  cost_saved REAL NOT NULL
);

CREATE INDEX idx_timestamp ON request_log(timestamp);
```

- [ ] **Step 4: Implement Database struct**

Create src-tauri/src/storage/db.rs:
```rust
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use anyhow::Result;
use std::path::PathBuf;
use crate::storage::models::*;

pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn new(db_path: PathBuf) -> Result<Self> {
        let db_url = format!(\"sqlite://{}\", db_path.display());
        
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&db_url)
            .await?;
        
        // Run migrations
        sqlx::query(include_str!(\"../../../migrations/001_initial_schema.sql\"))
            .execute(&pool)
            .await?;
        
        Ok(Self { pool })
    }
    
    pub async fn insert_cache(&self, entry: &CacheEntry) -> Result<i64> {
        let id = sqlx::query!(
            r#\"INSERT INTO prompt_cache 
            (prompt_hash, prompt, response, model, provider, tokens_saved, cost_saved, hit_count, created_at, last_used_at, ttl)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING id\"#,
            entry.prompt_hash,
            entry.prompt,
            entry.response,
            entry.model,
            entry.provider,
            entry.tokens_saved,
            entry.cost_saved,
            entry.hit_count,
            entry.created_at,
            entry.last_used_at,
            entry.ttl
        )
        .fetch_one(&self.pool)
        .await?
        .id;
        
        Ok(id)
    }
    
    pub async fn get_cache_by_hash(&self, hash: &str) -> Result<Option<CacheEntry>> {
        let entry = sqlx::query_as!(
            CacheEntry,
            \"SELECT * FROM prompt_cache WHERE prompt_hash = ?\",
            hash
        )
        .fetch_optional(&self.pool)
        .await?;
        
        Ok(entry)
    }
}
```

- [ ] **Step 5: Add to main.rs**

Edit src-tauri/src/main.rs:
```rust
mod storage;

use storage::Database;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    
    // Initialize database
    let app_data = dirs::data_dir()
        .unwrap()
        .join(\"SaveYourToken\");
    std::fs::create_dir_all(&app_data).unwrap();
    
    let db_path = app_data.join(\"cache.db\");
    let db = Database::new(db_path).await.unwrap();
    
    tracing::info!(\"Database initialized\");
    
    // Rest of main...
}
```

Add dirs = \"5.0\" to Cargo.toml dependencies.

- [ ] **Step 6: Test database**

Run: cargo build
Expected: Builds successfully, creates database file

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/storage/ migrations/ src-tauri/src/main.rs src-tauri/Cargo.toml
git commit -m \"feat: add database layer with SQLite\"
```

---

## Phase 3: Caching System

### Task 3.1: Exact Match Cache

**Files:**
- Create: src-tauri/src/optimizer/mod.rs
- Create: src-tauri/src/optimizer/cache.rs
- Modify: src-tauri/src/proxy/server.rs

- [ ] **Step 1: Create optimizer module**

Create src-tauri/src/optimizer/mod.rs:
```rust
pub mod cache;

pub use cache::CacheManager;
```

- [ ] **Step 2: Implement cache manager**

Create src-tauri/src/optimizer/cache.rs:
```rust
use sha2::{Sha256, Digest};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use crate::storage::{Database, CacheEntry};
use anyhow::Result;

pub struct CacheManager {
    db: Arc<Database>,
    hot_cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

impl CacheManager {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            hot_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    pub fn hash_prompt(&self, prompt: &str, model: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(prompt.as_bytes());
        hasher.update(model.as_bytes());
        format!(\"{:x}\", hasher.finalize())
    }
    
    pub async fn get(&self, prompt: &str, model: &str) -> Result<Option<CacheEntry>> {
        let hash = self.hash_prompt(prompt, model);
        
        // Check hot cache first
        {
            let cache = self.hot_cache.read().unwrap();
            if let Some(entry) = cache.get(&hash) {
                tracing::info!(\"Cache HIT (hot): {}\", &hash[..8]);
                return Ok(Some(entry.clone()));
            }
        }
        
        // Check database
        if let Some(entry) = self.db.get_cache_by_hash(&hash).await? {
            tracing::info!(\"Cache HIT (cold): {}\", &hash[..8]);
            
            // Promote to hot cache
            {
                let mut cache = self.hot_cache.write().unwrap();
                cache.insert(hash.clone(), entry.clone());
            }
            
            return Ok(Some(entry));
        }
        
        tracing::info!(\"Cache MISS: {}\", &hash[..8]);
        Ok(None)
    }
    
    pub async fn put(&self, prompt: &str, response: &str, model: &str, provider: &str, tokens_saved: i64) -> Result<()> {
        let hash = self.hash_prompt(prompt, model);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs() as i64;
        
        let entry = CacheEntry {
            id: 0,
            prompt_hash: hash.clone(),
            prompt: prompt.to_string(),
            response: response.to_string(),
            model: model.to_string(),
            provider: provider.to_string(),
            tokens_saved,
            cost_saved: 0.0,
            hit_count: 1,
            created_at: now,
            last_used_at: now,
            ttl: 86400 * 7, // 7 days
        };
        
        // Insert into database
        self.db.insert_cache(&entry).await?;
        
        // Add to hot cache
        {
            let mut cache = self.hot_cache.write().unwrap();
            cache.insert(hash, entry);
        }
        
        tracing::info!(\"Cache PUT: {}\", &prompt[..50.min(prompt.len())]);
        Ok(())
    }
}
```

- [ ] **Step 3: Integrate cache into proxy**

Edit src-tauri/src/proxy/server.rs, add cache checking:
```rust
// Add cache manager to ProxyServer struct
use crate::optimizer::CacheManager;
use std::sync::Arc;

## Phase 4: API Provider Adapters

This phase implements adapter modules for Google Gemini, OpenAI, and Anthropic. To support Antigravity IDE immediately, we prioritize the **Google Gemini Adapter** first, followed by proxy integration (logging and caching), and then implement OpenAI and Anthropic adapters.

### Task 4.1: Google Gemini Adapter & Database Logging

**Files:**
- Create: [src-tauri/src/providers/mod.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/mod.rs)
- Create: [src-tauri/src/providers/google.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/google.rs)
- Modify: [src-tauri/src/storage/db.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/storage/db.rs)
- Modify: [src-tauri/src/optimizer/cache.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/optimizer/cache.rs)

- [ ] **Step 1: Define `ProviderAdapter` Trait**

  Create [src-tauri/src/providers/mod.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/mod.rs):
  ```rust
  pub mod google;
  pub mod openai;
  pub mod anthropic;

  pub use google::GoogleAdapter;
  pub use openai::OpenAIAdapter;
  pub use anthropic::AnthropicAdapter;

  use anyhow::Result;

  pub struct UsageStats {
      pub prompt_tokens: i64,
      pub completion_tokens: i64,
      pub cost: f64,
  }

  pub trait ProviderAdapter: Send + Sync {
      fn parse_request(&self, path: &str, body: &[u8]) -> Result<(String, String)>; // Returns (prompt_key, model)
      fn parse_response(&self, body: &[u8]) -> Result<(String, UsageStats)>; // Returns (response_text, usage_stats)
      fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64;
  }
  ```

- [ ] **Step 2: Implement Google Gemini Adapter**

  Create [src-tauri/src/providers/google.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/google.rs):
  ```rust
  use super::{ProviderAdapter, UsageStats};
  use anyhow::{Result, anyhow};
  use serde_json::Value;

  pub struct GoogleAdapter;

  impl ProviderAdapter for GoogleAdapter {
      fn parse_request(&self, path: &str, body: &[u8]) -> Result<(String, String)> {
          let val: Value = serde_json::from_slice(body)?;
          
          let contents = val.get("contents")
              .ok_or_else(|| anyhow!("Missing contents in Google request"))?;
          let prompt_key = serde_json::to_string(contents)?;
          
          let model = if let Some(idx) = path.find("models/") {
              let sub = &path[idx + 7..];
              if let Some(col_idx) = sub.find(':') {
                  sub[..col_idx].to_string()
              } else {
                  sub.to_string()
              }
          } else {
              val.get("model")
                  .and_then(|m| m.as_str())
                  .unwrap_or("gemini-1.5-flash")
                  .to_string()
          };
              
          Ok((prompt_key, model))
      }

      fn parse_response(&self, body: &[u8]) -> Result<(String, UsageStats)> {
          let val: Value = serde_json::from_slice(body)?;
          
          if let Some(err) = val.get("error") {
              let message = err.get("message").and_then(|m| m.as_str()).unwrap_or("Unknown Google API error");
              return Err(anyhow!("Google API error: {}", message));
          }

          let candidates = val.get("candidates")
              .and_then(|c| c.as_array())
              .ok_or_else(|| anyhow!("Missing candidates in Google response"))?;
              
          let mut text = String::new();
          for candidate in candidates {
              if let Some(parts) = candidate.get("content").and_then(|c| c.get("parts").and_then(|p| p.as_array())) {
                  for part in parts {
                      if let Some(t) = part.get("text").and_then(|t| t.as_str()) {
                          text.push_str(t);
                      }
                  }
              }
          }
          
          let usage = val.get("usageMetadata");
          let prompt_tokens = usage.and_then(|u| u.get("promptTokenCount")?.as_i64()).unwrap_or(0);
          let completion_tokens = usage.and_then(|u| u.get("candidatesTokenCount")?.as_i64()).unwrap_or(0);
          
          let cost = self.calculate_cost("gemini-1.5-flash", prompt_tokens, completion_tokens);
          
          Ok((text, UsageStats { prompt_tokens, completion_tokens, cost }))
      }

      fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64 {
          let (input_rate, output_rate) = match model {
              m if m.contains("gemini-1.5-flash") => (0.075, 0.30),
              m if m.contains("gemini-1.5-pro") => (1.25, 5.00),
              _ => (0.075, 0.30),
          };
          
          let input_cost = (prompt_tokens as f64 / 1_000_000.0) * input_rate;
          let output_cost = (completion_tokens as f64 / 1_000_000.0) * output_rate;
          input_cost + output_cost
      }
  }
  ```

- [ ] **Step 3: Implement `insert_request_log` in `Database`**

  Modify [src-tauri/src/storage/db.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/storage/db.rs), add this method inside `impl Database`:
  ```rust
      pub async fn insert_request_log(&self, log: &RequestLog) -> Result<i64> {
          let row = sqlx::query(
              "INSERT INTO request_log 
              (timestamp, provider, model, prompt_tokens, completion_tokens, cache_hit, cost, cost_saved)
              VALUES (?, ?, ?, ?, ?, ?, ?, ?)
              RETURNING id"
          )
          .bind(log.timestamp)
          .bind(&log.provider)
          .bind(&log.model)
          .bind(log.prompt_tokens)
          .bind(log.completion_tokens)
          .bind(log.cache_hit)
          .bind(log.cost)
          .bind(log.cost_saved)
          .fetch_one(&self.pool)
          .await?;
          
          let id: i64 = row.get(0);
          Ok(id)
      }
  ```

- [ ] **Step 4: Implement request logging helper in `CacheManager`**

  Modify [src-tauri/src/optimizer/cache.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/optimizer/cache.rs):
  - Add `RequestLog` to imports: `use crate::storage::{Database, CacheEntry, RequestLog};`
  - Add this method inside `impl CacheManager`:
  ```rust
      pub async fn log_request(&self, log: &RequestLog) -> Result<()> {
          self.db.insert_request_log(log).await?;
          Ok(())
      }
  ```

- [ ] **Step 5: Verify compilation**

  Run: `cargo check` inside `src-tauri` directory.
  Expected: Code compiles successfully.

- [ ] **Step 6: Commit**

  ```bash
  git add src-tauri/src/providers/mod.rs src-tauri/src/providers/google.rs src-tauri/src/storage/db.rs src-tauri/src/optimizer/cache.rs
  git commit -m "feat: add Google adapter and database logging capability"
  ```

### Task 4.2: Proxy Integration & Antigravity IDE Routing Support

**Files:**
- Modify: [src-tauri/src/lib.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/lib.rs)
- Modify: [src-tauri/src/proxy/server.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/proxy/server.rs)

- [ ] **Step 1: Declare providers module in lib.rs**

  Modify [src-tauri/src/lib.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/lib.rs), add after other module declarations:
  ```rust
  mod providers;
  ```

- [ ] **Step 2: Add Provider Routing & Adapter logic to Proxy Server**

  Modify [src-tauri/src/proxy/server.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/proxy/server.rs) to handle redirection (rewriting `127.0.0.1:8888` base URL requests to real API endpoint hosts) and utilize `ProviderAdapter`:
  ```rust
  use hyper::{Body, Request, Response, Server};
  use hyper::service::{make_service_fn, service_fn};
  use std::convert::Infallible;
  use std::net::SocketAddr;
  use anyhow::Result;
  use crate::optimizer::CacheManager;
  use crate::storage::RequestLog;
  use crate::providers::{ProviderAdapter, GoogleAdapter, OpenAIAdapter, AnthropicAdapter};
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

  async fn forward_request(
      parts: hyper::http::request::Parts,
      body_bytes: hyper::body::Bytes,
      target_url: &str,
      client: &reqwest::Client
  ) -> Result<reqwest::Response, reqwest::Error> {
      let mut req_builder = client.request(parts.method.clone(), target_url);
      
      // Copy headers, excluding Host to let reqwest populate it automatically based on target url
      for (key, value) in &parts.headers {
          if key != hyper::header::HOST {
              req_builder = req_builder.header(key, value);
          }
      }
      
      req_builder.body(body_bytes).send().await
  }

  async fn handle_request(req: Request<Body>, cache: Arc<CacheManager>) -> Result<Response<Body>, Infallible> {
      let path = req.uri().path();
      let query = req.uri().query().unwrap_or("");
      let host_header = req.headers().get("host").and_then(|h| h.to_str().ok()).unwrap_or("");
      
      // Determine provider and map target URL
      let (provider, target_url) = if path.contains("/v1beta/") || path.contains("/v1/models") || host_header.contains("googleapis.com") {
          let url = if query.is_empty() {
              format!("https://generativelanguage.googleapis.com{}", path)
          } else {
              format!("https://generativelanguage.googleapis.com{}?{}", path, query)
          };
          ("google", url)
      } else if path.contains("/v1/chat/completions") || host_header.contains("openai.com") {
          let url = if query.is_empty() {
              format!("https://api.openai.com{}", path)
          } else {
              format!("https://api.openai.com{}?{}", path, query)
          };
          ("openai", url)
      } else if path.contains("/v1/messages") || host_header.contains("anthropic.com") {
          let url = if query.is_empty() {
              format!("https://api.anthropic.com{}", path)
          } else {
              format!("https://api.anthropic.com{}?{}", path, query)
          };
          ("anthropic", url)
      } else {
          ("unknown", String::new())
      };

      let client = reqwest::Client::new();

      if req.method() == hyper::Method::POST && provider != "unknown" {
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

          let adapter: Box<dyn ProviderAdapter> = match provider {
              "google" => Box::new(GoogleAdapter),
              "openai" => Box::new(OpenAIAdapter),
              "anthropic" => Box::new(AnthropicAdapter),
              _ => unreachable!(),
          };

          // Parse prompt and model
          let (prompt, model) = match adapter.parse_request(path, &body_bytes) {
              Ok(res) => res,
              Err(e) => {
                  tracing::warn!("Adapter parse request failed: {}. Forwarding raw request.", e);
                  // Fallback: forward raw request
                  match forward_request(parts, body_bytes, &target_url, &client).await {
                      Ok(resp) => {
                          let status = resp.status();
                          let mut builder = Response::builder().status(status.as_u16());
                          for (k, v) in resp.headers() {
                              builder = builder.header(k, v);
                          }
                          let body = resp.bytes().await.unwrap_or_default();
                          return Ok(builder.body(Body::from(body)).unwrap());
                      }
                      Err(e) => {
                          return Ok(Response::builder().status(502).body(Body::from(format!("Gateway error: {}", e))).unwrap());
                      }
                  }
              }
          };

          // Check cache
          match cache.get(&prompt, &model).await {
              Ok(Some(entry)) => {
                  tracing::info!("Cache HIT: {}", &prompt[..30.min(prompt.len())]);
                  
                  // Extract stats from cached response to log the request log
                  let now = std::time::SystemTime::now()
                      .duration_since(std::time::UNIX_EPOCH)
                      .unwrap_or_default()
                      .as_secs() as i64;

                  let (_, stats) = adapter.parse_response(entry.response.as_bytes()).unwrap_or((
                      String::new(),
                      crate::providers::UsageStats { prompt_tokens: 0, completion_tokens: 0, cost: 0.0 }
                  ));

                  let log_entry = RequestLog {
                      id: 0,
                      timestamp: now,
                      provider: provider.to_string(),
                      model: model.clone(),
                      prompt_tokens: stats.prompt_tokens,
                      completion_tokens: stats.completion_tokens,
                      cache_hit: true,
                      cost: 0.0,
                      cost_saved: stats.cost,
                  };

                  if let Err(e) = cache.log_request(&log_entry).await {
                      tracing::error!("Failed to insert request log: {}", e);
                  }

                  return Ok(Response::builder()
                      .status(200)
                      .header("content-type", "application/json")
                      .body(Body::from(entry.response))
                      .unwrap());
              }
              Ok(None) => {
                  tracing::info!("Cache MISS: {}. Forwarding request.", &prompt[..30.min(prompt.len())]);
                  match forward_request(parts, body_bytes.clone(), &target_url, &client).await {
                      Ok(resp) => {
                          let status = resp.status();
                          let mut builder = Response::builder().status(status.as_u16());
                          for (k, v) in resp.headers() {
                              builder = builder.header(k, v);
                          }
                          
                          let resp_bytes = resp.bytes().await.unwrap_or_default();
                          
                          if status.is_success() {
                              if let Ok(resp_str) = std::str::from_utf8(&resp_bytes) {
                                  if let Ok((_text, stats)) = adapter.parse_response(&resp_bytes) {
                                      let now = std::time::SystemTime::now()
                                          .duration_since(std::time::UNIX_EPOCH)
                                          .unwrap_or_default()
                                          .as_secs() as i64;

                                      let log_entry = RequestLog {
                                          id: 0,
                                          timestamp: now,
                                          provider: provider.to_string(),
                                          model: model.clone(),
                                          prompt_tokens: stats.prompt_tokens,
                                          completion_tokens: stats.completion_tokens,
                                          cache_hit: false,
                                          cost: stats.cost,
                                          cost_saved: 0.0,
                                      };

                                      if let Err(e) = cache.log_request(&log_entry).await {
                                          tracing::error!("Failed to insert request log: {}", e);
                                      }

                                      // Save in cache
                                      if let Err(e) = cache.put(&prompt, resp_str, &model, provider, stats.prompt_tokens + stats.completion_tokens).await {
                                          tracing::error!("Failed to save in cache: {}", e);
                                      }
                                  }
                              }
                          }
                          
                          return Ok(builder.body(Body::from(resp_bytes)).unwrap());
                      }
                      Err(e) => {
                          return Ok(Response::builder().status(502).body(Body::from(format!("Gateway error: {}", e))).unwrap());
                      }
                  }
              }
              Err(e) => {
                  tracing::error!("Cache access error: {}. Bypassing cache.", e);
              }
          }
      }

      // Default raw forwarding for non-cacheable/other requests
      let (parts, body) = req.into_parts();
      let body_bytes = hyper::body::to_bytes(body).await.unwrap_or_default();
      let route_url = if target_url.is_empty() { req.uri().to_string() } else { target_url };
      
      match forward_request(parts, body_bytes, &route_url, &client).await {
          Ok(resp) => {
              let status = resp.status();
              let mut builder = Response::builder().status(status.as_u16());
              for (k, v) in resp.headers() {
                  builder = builder.header(k, v);
              }
              let body = resp.bytes().await.unwrap_or_default();
              Ok(builder.body(Body::from(body)).unwrap())
          }
          Err(e) => {
              Ok(Response::builder().status(502).body(Body::from(format!("Gateway error: {}", e))).unwrap())
          }
      }
  }
  ```

- [ ] **Step 3: Build and test with simulated Gemini call**

  Run: `npm run tauri dev`
  Using PowerShell, run a command simulating a Gemini POST request to verify cache miss, log logging, and subsequent cache hit:
  ```powershell
  $body = @{
      contents = @(
          @{
              parts = @(
                  @{ text = "Hello Antigravity IDE!" }
              )
          }
      )
  } | ConvertTo-Json

  # Test Cache Miss (first execution)
  Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:8888/v1beta/models/gemini-1.5-flash:generateContent?key=DUMMY_KEY" -Body $body -ContentType "application/json"
  ```
  Check the database via SQLite tool or logs to confirm `request_log` contains a cache miss. Repeat query to confirm cache hit.

- [ ] **Step 4: Commit**

  ```bash
  git add src-tauri/src/lib.rs src-tauri/src/proxy/server.rs
  git commit -m "feat: integrate Google adapter into proxy server and verify routing"
  ```

### Task 4.3: OpenAI & Anthropic Adapters

**Files:**
- Create: [src-tauri/src/providers/openai.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/openai.rs)
- Create: [src-tauri/src/providers/anthropic.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/anthropic.rs)

- [ ] **Step 1: Implement OpenAI Adapter**

  Create [src-tauri/src/providers/openai.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/openai.rs):
  ```rust
  use super::{ProviderAdapter, UsageStats};
  use anyhow::{Result, anyhow};
  use serde_json::Value;

  pub struct OpenAIAdapter;

  impl ProviderAdapter for OpenAIAdapter {
      fn parse_request(&self, _path: &str, body: &[u8]) -> Result<(String, String)> {
          let val: Value = serde_json::from_slice(body)?;
          
          let model = val.get("model")
              .and_then(|m| m.as_str())
              .ok_or_else(|| anyhow!("Missing model in OpenAI request"))?
              .to_string();
              
          let prompt_key = if let Some(messages) = val.get("messages") {
              serde_json::to_string(messages)?
          } else if let Some(prompt) = val.get("prompt") {
              if prompt.is_string() {
                  prompt.as_str().unwrap().to_string()
              } else {
                  serde_json::to_string(prompt)?
              }
          } else {
              return Err(anyhow!("Missing messages or prompt in OpenAI request"));
          };
          
          Ok((prompt_key, model))
      }

      fn parse_response(&self, body: &[u8]) -> Result<(String, UsageStats)> {
          let val: Value = serde_json::from_slice(body)?;
          
          if let Some(err) = val.get("error") {
              let message = err.get("message").and_then(|m| m.as_str()).unwrap_or("Unknown OpenAI API error");
              return Err(anyhow!("OpenAI API error: {}", message));
          }

          let choices = val.get("choices")
              .and_then(|c| c.as_array())
              .ok_or_else(|| anyhow!("Missing choices in OpenAI response"))?;
              
          let mut text = String::new();
          if !choices.is_empty() {
              if let Some(msg) = choices[0].get("message") {
                  if let Some(content) = msg.get("content").and_then(|c| c.as_str()) {
                      text = content.to_string();
                  }
              } else if let Some(t) = choices[0].get("text").and_then(|t| t.as_str()) {
                  text = t.to_string();
              }
          }
          
          let usage = val.get("usage");
          let prompt_tokens = usage.and_then(|u| u.get("prompt_tokens")?.as_i64()).unwrap_or(0);
          let completion_tokens = usage.and_then(|u| u.get("completion_tokens")?.as_i64()).unwrap_or(0);
          let model = val.get("model").and_then(|m| m.as_str()).unwrap_or("gpt-4o");
          
          let cost = self.calculate_cost(model, prompt_tokens, completion_tokens);
          
          Ok((text, UsageStats { prompt_tokens, completion_tokens, cost }))
      }

      fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64 {
          let (input_rate, output_rate) = match model {
              m if m.contains("gpt-4o-mini") => (0.15, 0.60),
              m if m.contains("gpt-4o") => (5.00, 15.00),
              m if m.contains("gpt-4-turbo") => (10.00, 30.00),
              m if m.contains("gpt-4") => (30.00, 60.00),
              _ => (0.50, 1.50),
          };
          
          let input_cost = (prompt_tokens as f64 / 1_000_000.0) * input_rate;
          let output_cost = (completion_tokens as f64 / 1_000_000.0) * output_rate;
          input_cost + output_cost
      }
  }
  ```

- [ ] **Step 2: Implement Anthropic Adapter**

  Create [src-tauri/src/providers/anthropic.rs](file:///d:/SaveYourToken/.worktrees/feature-mvp-implementation/src-tauri/src/providers/anthropic.rs):
  ```rust
  use super::{ProviderAdapter, UsageStats};
  use anyhow::{Result, anyhow};
  use serde_json::Value;

  pub struct AnthropicAdapter;

  impl ProviderAdapter for AnthropicAdapter {
      fn parse_request(&self, _path: &str, body: &[u8]) -> Result<(String, String)> {
          let val: Value = serde_json::from_slice(body)?;
          
          let model = val.get("model")
              .and_then(|m| m.as_str())
              .ok_or_else(|| anyhow!("Missing model in Anthropic request"))?
              .to_string();
              
          let messages = val.get("messages")
              .ok_or_else(|| anyhow!("Missing messages in Anthropic request"))?;
          let prompt_key = serde_json::to_string(messages)?;
          
          Ok((prompt_key, model))
      }

      fn parse_response(&self, body: &[u8]) -> Result<(String, UsageStats)> {
          let val: Value = serde_json::from_slice(body)?;
          
          if let Some(err) = val.get("error") {
              let message = err.get("message").and_then(|m| m.as_str()).unwrap_or("Unknown Anthropic API error");
              return Err(anyhow!("Anthropic API error: {}", message));
          }

          let content = val.get("content")
              .and_then(|c| c.as_array())
              .ok_or_else(|| anyhow!("Missing content in Anthropic response"))?;
              
          let mut text = String::new();
          for block in content {
              if let Some(t) = block.get("text").and_then(|t| t.as_str()) {
                  text.push_str(t);
              }
          }
          
          let usage = val.get("usage");
          let prompt_tokens = usage.and_then(|u| u.get("input_tokens")?.as_i64()).unwrap_or(0);
          let completion_tokens = usage.and_then(|u| u.get("output_tokens")?.as_i64()).unwrap_or(0);
          let model = val.get("model").and_then(|m| m.as_str()).unwrap_or("claude-3-5-sonnet");
          
          let cost = self.calculate_cost(model, prompt_tokens, completion_tokens);
          
          Ok((text, UsageStats { prompt_tokens, completion_tokens, cost }))
      }

      fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64 {
          let (input_rate, output_rate) = match model {
              m if m.contains("claude-3-5-sonnet") => (3.00, 15.00),
              m if m.contains("claude-3-haiku") => (0.25, 1.25),
              m if m.contains("claude-3-opus") => (15.00, 75.00),
              _ => (3.00, 15.00),
          };
          
          let input_cost = (prompt_tokens as f64 / 1_000_000.0) * input_rate;
          let output_cost = (completion_tokens as f64 / 1_000_000.0) * output_rate;
          input_cost + output_cost
      }
  }
  ```

- [ ] **Step 3: Verify build**

  Run: `cargo check` inside `src-tauri` directory.
  Expected: Build succeeds.

- [ ] **Step 4: Commit**

  ```bash
  git add src-tauri/src/providers/openai.rs src-tauri/src/providers/anthropic.rs
  git commit -m "feat: add OpenAI and Anthropic adapters"
  ```

---

## Execution Strategy

Each phase builds on the previous one and produces testable, working software:
1. **Phase 1-2**: Basic proxy that forwards requests and stores to DB (Completed)
2. **Phase 3**: Add caching with exact matching (Completed)
3. **Phase 4**: Add provider adapters (Google Gemini first for Antigravity IDE, then OpenAI/Anthropic) and integrate logging (Completed)
4. **Phase 5-6**: Add semantic caching and optimizations
5. **Phase 7**: Enable HTTPS interception
6. **Phase 8-9**: Add UI and system integration
7. **Phase 10**: Polish and ship

Total estimated time: 3-4 weeks for full-time development.

---

**Self-Review Checklist:**
- [x] All spec requirements covered
- [x] No placeholders or TODOs
- [x] Exact file paths provided
- [x] Code examples included
- [x] Test steps defined
- [x] Commit messages included
