# HTTPS CONNECT Tunnel Support Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add HTTP CONNECT tunnel support to the SaveYourToken proxy server to allow transparent HTTPS connections (e.g., to Gemini API) to pass through the proxy without interception (Phase 7a).

**Architecture:** Detect HTTP `CONNECT` request method in the proxy handler, establish a direct TCP connection from the proxy to the target host:port, return `200 Connection Established` to the client, upgrade the connection to raw TCP, and forward bytes bidirectionally using `tokio::io::copy_bidirectional`.

**Tech Stack:** Rust, Hyper 0.14, Tokio 1.35.

---

## Proposed Changes

### Task 1: Create Tunnel Module

**Files:**
- Create: [src-tauri/src/proxy/tunnel.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/tunnel.rs)
- Modify: [src-tauri/src/proxy/mod.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/mod.rs)

- [ ] **Step 1: Declare tunnel module in mod.rs**

  Add `pub mod tunnel;` to [src-tauri/src/proxy/mod.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/mod.rs):
  ```rust
  pub mod server;
  pub mod tunnel;
  ```

- [ ] **Step 2: Implement handle_connect in tunnel.rs**

  Create [src-tauri/src/proxy/tunnel.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/tunnel.rs) with the following content:
  ```rust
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
  ```

- [ ] **Step 3: Verify build**

  Run:
  ```powershell
  $env:LIBRARY_PATH = "C:\Users\nhutb\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained"
  $env:Path = "D:\SaveYourToken\w64devkit\bin;C:\Users\nhutb\.cargo\bin;" + $env:Path
  C:\Users\nhutb\.cargo\bin\cargo.exe check --manifest-path src-tauri/Cargo.toml
  ```
  Expected: Build succeeds without errors.

- [ ] **Step 4: Commit**

  ```bash
  git add src-tauri/src/proxy/mod.rs src-tauri/src/proxy/tunnel.rs
  git commit -m "feat: implement HTTP CONNECT tunnel module"
  ```

---

## Task 2: Integrate Tunneling in Proxy Server

**Files:**
- Modify: [src-tauri/src/proxy/server.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/server.rs)

- [ ] **Step 1: Route CONNECT requests to handle_connect**

  Modify [src-tauri/src/proxy/server.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/server.rs) to handle CONNECT requests. Insert the routing branch in the `handle_request` function before `req.method() == hyper::Method::POST`:

  Target:
  ```rust
      let client = reqwest::Client::new();
      
      if req.method() == hyper::Method::POST {
  ```

  Replacement:
  ```rust
      let client = reqwest::Client::new();

      if req.method() == hyper::Method::CONNECT {
          return super::tunnel::handle_connect(req).await;
      }
      
      if req.method() == hyper::Method::POST {
  ```

- [ ] **Step 2: Verify build**

  Run:
  ```powershell
  $env:LIBRARY_PATH = "C:\Users\nhutb\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained"
  $env:Path = "D:\SaveYourToken\w64devkit\bin;C:\Users\nhutb\.cargo\bin;" + $env:Path
  C:\Users\nhutb\.cargo\bin\cargo.exe check --manifest-path src-tauri/Cargo.toml
  ```
  Expected: Build succeeds with 0 errors.

- [ ] **Step 3: Commit**

  ```bash
  git add src-tauri/src/proxy/server.rs
  git commit -m "feat: route HTTP CONNECT requests to tunnel handler"
  ```

---

## Verification Plan

### Manual Verification
1. Run the Tauri dev server:
   ```powershell
   $env:LIBRARY_PATH = "C:\Users\nhutb\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\lib\self-contained"
   $env:Path = "D:\SaveYourToken\w64devkit\bin;C:\Users\nhutb\.cargo\bin;" + $env:Path
   npm run tauri dev
   ```
2. In another terminal, test proxying HTTPS traffic:
   ```powershell
   $env:HTTPS_PROXY="http://127.0.0.1:8888"
   curl.exe -v https://generativelanguage.googleapis.com/
   ```
3. Verify that the proxy output logs show:
   - "Received CONNECT request for target: generativelanguage.googleapis.com:443"
   - "Connection upgraded successfully..."
   - "Established upstream TCP connection..."
4. Verify that `curl` receives a successful response from Google (e.g. `404 Not Found` or a standard Google API response, indicating the HTTPS connection completed successfully through the tunnel).
