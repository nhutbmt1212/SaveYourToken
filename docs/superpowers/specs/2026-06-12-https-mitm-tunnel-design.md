# HTTPS MITM Tunnel Design Spec (Phase 7b)

## Goal
Implement full TLS MITM support for the SaveYourToken proxy so that HTTPS traffic to AI provider APIs can be terminated, inspected, and cached while preserving a seamless developer experience.

## Scope (Phase 7b)
- **Root CA generation** – auto‑generate a self‑signed root CA on first launch and guide the user to install it into Windows *Trusted Root Certification Authorities*.
- **Per‑domain certificates** – generate leaf certificates on‑the‑fly using `rcgen` for each target host (e.g. `generativelanguage.googleapis.com`, `api.openai.com`, `api.anthropic.com`). Cache them in memory for reuse.
- **TLS termination** – terminate TLS with `rustls`, forward the raw HTTP request to the existing request‑forwarding pipeline.
- **Whitelist / bypass** – allow the user to configure a whitelist of domains that should bypass MITM (e.g. internal services).
- **Encryption of CA private key** – store the CA private key encrypted with Windows DPAPI (user‑specific) to protect it at rest.
- **Performance target** – keep TLS termination latency overhead to **5 – 15 ms** per request (balanced).

## Architecture & Design

### Request Flow
```
Client → CONNECT request → Proxy Server
                              ↓
                    [Check whitelist]
                              ↓
                     [TLS Termination]
                              ↓
                  [Generate/Fetch Leaf Cert]
                              ↓
                    [Decrypt HTTP Request]
                              ↓
              [Optimization Pipeline (cache, etc.)]
                              ↓
                  [Forward to Upstream Provider]
                              ↓
              [Response back through TLS tunnel]
                              ↓
                           Client
```

### Components

#### 1. Root CA Management (`cert_authority.rs`)
- **First-run detection**: Check if `%APPDATA%\SaveYourToken\ca_cert.pem` exists
- **CA generation**: Use `rcgen::CertificateParams::new` with:
  - `subject_alt_names`: Empty (root CA)
  - `is_ca`: true
  - `key_usages`: `KeyUsage::DigitalSignature`, `KeyUsage::KeyCertSign`, `KeyUsage::CrlSign`
  - Valid for 10 years
- **Private key encryption**: Use `winapi::um::dpapi::CryptProtectData` to encrypt the PEM-encoded private key before writing to `ca_key.enc`
- **Installation wizard**: Display a dialog with step-by-step instructions to install the CA into Windows Trusted Root using `certutil -addstore root ca_cert.pem`

#### 2. Dynamic Certificate Generation (`cert_resolver.rs`)
- **Cert cache**: `Arc<RwLock<HashMap<String, Arc<rustls::sign::CertifiedKey>>>>`
- **On cache miss**: Generate a new leaf certificate signed by the root CA:
  - `subject_alt_names`: Target hostname (e.g., `api.openai.com`)
  - `is_ca`: false
  - `key_usages`: `KeyUsage::DigitalSignature`, `KeyUsage::KeyEncipherment`
  - Valid for 90 days
- **TTL**: Certificates expire from cache after 1 hour (refresh if still in use)
- **Implementation**: Custom `rustls::server::ResolvesServerCert` trait that queries the cache

#### 3. TLS Server Configuration (`tls_server.rs`)
- **rustls ServerConfig**:
  - Use custom `ResolvesServerCert` (cert_resolver)
  - Protocol versions: TLS 1.2 and 1.3
  - Cipher suites: Default rustls secure suites
- **Connection upgrade**: After responding `200 OK` to CONNECT, call `hyper::upgrade::on(req)` and wrap the upgraded stream in `rustls::ServerConnection`
- **Handshake**: Perform TLS handshake, then pass decrypted stream to existing HTTP parser

#### 4. Whitelist Management (`whitelist.rs`)
- **Config file**: `%APPDATA%\SaveYourToken\settings.toml`
  ```toml
  [mitm]
  bypass_domains = ["localhost", "127.0.0.1", "internal.corp.com"]
  ```
- **Check logic**: Before TLS termination, check if target host matches any whitelist entry (exact match or wildcard)
- **Bypass behavior**: If matched, use the existing raw TCP tunnel (Phase 7a) instead of MITM

#### 5. Integration with Proxy Server (`server.rs`)
- **Modified CONNECT handler**:
  1. Parse target `host:port`
  2. Check whitelist → if matched, delegate to `tunnel::handle_connect` (Phase 7a)
  3. Otherwise, delegate to `tls_tunnel::handle_mitm_connect`
- **New `tls_tunnel` module**:
  - Respond `200 OK`
  - Upgrade connection
  - Perform TLS handshake with dynamic cert
  - Parse HTTP request from decrypted stream
  - Pass to existing `handle_request` pipeline (cache, providers, etc.)
  - Encrypt response and stream back to client

### Data Storage

**New files in `%APPDATA%\SaveYourToken\`:**
- `ca_cert.pem` – Root CA certificate (public, can be shared)
- `ca_key.enc` – Root CA private key (DPAPI-encrypted)
- `settings.toml` – User configuration including whitelist

### Performance Considerations
- **Cert generation**: ~1 ms (cached for 1 hour per domain)
- **TLS handshake**: ~2-3 ms with rustls
- **Total overhead**: 5-15 ms target (balanced performance)
- **Memory**: ~500 KB for cert cache (assuming 100 cached domains × ~5 KB each)

### Security
- **Root CA private key**: Encrypted with DPAPI (user-specific, survives reboot but not account transfer)
- **Cert validation**: Client validates the chain back to the installed root CA
- **Whitelist**: Prevents MITM for sensitive internal services
- **No key export**: No UI to export the CA private key (reduce attack surface)

## Verification Plan

### Manual Verification
1. **First-run CA installation**:
   - Delete `%APPDATA%\SaveYourToken\ca_cert.pem` if it exists
   - Launch the app
   - Verify wizard appears with installation instructions
   - Follow the wizard and install the CA
   - Verify it appears in Windows Certificate Manager under *Trusted Root Certification Authorities*

2. **TLS MITM test with curl**:
   ```powershell
   $env:HTTPS_PROXY="http://127.0.0.1:8888"
   curl -v https://api.openai.com/v1/models
   ```
   - Verify proxy logs:
     - `Received CONNECT request for target: api.openai.com:443`
     - `Generated leaf certificate for api.openai.com`
     - `TLS handshake completed`
     - `Decrypted HTTP request: GET /v1/models`
     - `Forwarding to upstream provider`
   - Verify curl succeeds (no TLS errors)

3. **Latency measurement**:
   ```powershell
   # Direct request (baseline)
   curl -w "%{time_total}\n" -o nul -s https://api.openai.com/v1/models
   
   # Through proxy
   $env:HTTPS_PROXY="http://127.0.0.1:8888"
   curl -w "%{time_total}\n" -o nul -s https://api.openai.com/v1/models
   ```
   - Verify overhead is < 15 ms

4. **Whitelist bypass test**:
   - Add `example.com` to `settings.toml`:
     ```toml
     [mitm]
     bypass_domains = ["example.com"]
     ```
   - Request `https://example.com/`:
     ```powershell
     curl -v https://example.com/
     ```
   - Verify proxy logs show `Bypassing MITM for whitelisted domain: example.com`
   - Verify the tunnel uses Phase 7a (raw TCP) instead of TLS termination

5. **DPAPI encryption check**:
   - Inspect `%APPDATA%\SaveYourToken\ca_key.enc`
   - Attempt to open with a text editor → should show binary gibberish (encrypted)
   - Verify the app can load it successfully (DPAPI decrypt works)

### Automated Tests (Future)
- Unit test for `CertResolver`: verify cache hit/miss logic
- Unit test for whitelist matcher: exact match, wildcard, case-insensitive
- Integration test: spin up local HTTPS server, verify proxy can intercept and forward

## Open Questions (Resolved)
- ✅ **Root CA storage**: Encrypt with DPAPI (user confirmed)
- ✅ **Performance budget**: Target 5-15 ms latency (user confirmed: balanced)
- ✅ **Supported providers**: All AI providers (Google, OpenAI, Anthropic, etc.) with user-configurable whitelist (user confirmed)

## Dependencies

**New Rust crates:**
- `rustls` (already in Cargo.toml via `hyper-rustls`)
- `rcgen = "0.11"` (already in Cargo.toml)
- `tokio-rustls` (for async TLS streams)
- `winapi = { version = "0.3", features = ["dpapi", "wincrypt"] }` (for DPAPI)
- `toml = "0.8"` (for settings.toml parsing)

**Existing crates (reuse):**
- `hyper`, `tokio`, `serde`, `tracing`

## Success Criteria
- ✅ Root CA generated on first run and guides user through installation
- ✅ Per-domain certificates generated and cached correctly
- ✅ TLS handshake succeeds with clients (curl, browsers, IDEs)
- ✅ HTTP requests are decrypted and passed to optimization pipeline
- ✅ Whitelist correctly bypasses MITM for configured domains
- ✅ CA private key is encrypted with DPAPI on disk
- ✅ Latency overhead stays within 5-15 ms (balanced target)
- ✅ No TLS errors in client (curl -v shows clean handshake)

---

**End of Design Document**

*Next Steps: User reviews this spec → Create implementation plan → Development*
