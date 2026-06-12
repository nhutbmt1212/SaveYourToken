# HTTPS CONNECT Tunnel Support Design Spec

## Goal
Enable the proxy server to support `HTTP CONNECT` requests, allowing clients (such as the Antigravity IDE) to establish secure HTTPS connections to downstream services (like Gemini API) through the proxy via raw TCP tunneling.

## Scope
This spec focuses on **Phase 7a: CONNECT Tunnel Support** only. It does not include TLS decryption/MITM, which will be implemented in a subsequent phase (Phase 7b).

## Architecture & Design

### Request Routing in Proxy Server
The proxy server's main handler will detect the request method:
- If `Method == CONNECT`, route to the TCP tunnel handler.
- If `Method == POST`, route to the existing AI provider API adapter and caching pipeline.
- Otherwise, reject or fallback.

### Tunneling Flow
1. Client sends a `CONNECT generativelanguage.googleapis.com:443 HTTP/1.1` request to the proxy.
2. Proxy parses the target host and port (`generativelanguage.googleapis.com:443`).
3. Proxy establishes a TCP connection to the upstream target using `tokio::net::TcpStream::connect`.
4. Proxy responds to the client with `HTTP/1.1 200 Connection Established`.
5. Proxy upgrades the HTTP connection to a raw TCP stream using `hyper::upgrade::on`.
6. Proxy copies bytes bidirectionally between the upgraded client stream and the upstream connection using `tokio::io::copy_bidirectional`.

## Proposed Changes

### [proxy]

#### [NEW] [tunnel.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/tunnel.rs)
Create a new file containing the connection upgrade and bidirectional copy logic:
- `pub async fn handle_connect(req: Request<Body>) -> Result<Response<Body>, Infallible>`
- Implements `hyper::upgrade::on(req)` and manages the background task for copying bytes.

#### [MODIFY] [server.rs](file:///D:/SaveYourToken/src-tauri/src/proxy/server.rs)
- Register `mod tunnel;` at the library or module level.
- In `handle_request`, check `req.method() == hyper::Method::CONNECT` and forward to `tunnel::handle_connect`.

## Verification Plan

### Manual Verification
1. Run the Tauri dev application with the Cargo path set:
   ```powershell
   $env:Path += ";C:\Users\nhutb\.cargo\bin"
   npm run tauri dev
   ```
2. In a separate terminal, test HTTPS tunneling via the proxy using `curl`:
   ```powershell
   $env:HTTPS_PROXY="http://127.0.0.1:8888"
   curl.exe -v https://generativelanguage.googleapis.com/
   ```
3. Verify that the proxy console logs:
   - "CONNECT request received for generativelanguage.googleapis.com:443"
   - "Tunnel established successfully"
4. Verify that the client receives a successful response from Google (e.g., a 404 or 403 HTML page, indicating the TLS connection went through successfully).
