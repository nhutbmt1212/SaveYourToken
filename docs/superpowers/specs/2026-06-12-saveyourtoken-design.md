# SaveYourToken - AI Token Optimization Proxy

**Design Specification v1.0**

---

**Date**: 2026-06-12  
**Author**: Design Brainstorming Session  
**Status**: Draft for Review  
**Target Platform**: Windows  
**Tech Stack**: Tauri + Rust + React

---

## 📋 Executive Summary

**SaveYourToken** là một desktop application cho Windows giúp các developers giảm chi phí sử dụng AI APIs một cách tối đa mà không ảnh hưởng đến chất lượng kết quả.

Ứng dụng hoạt động như một transparent HTTPS proxy nằm giữa IDE và các AI API providers (OpenAI, Anthropic, Google, Ollama...), áp dụng nhiều chiến lược tối ưu hóa thông minh bao gồm:
- Semantic caching (nhận diện prompts tương tự)
- Request deduplication
- Prompt compression
- Response streaming optimization
- Request batching

**Key Benefits:**
- ✅ Tiết kiệm 40-70% chi phí token
- ✅ Hoạt động với mọi IDE (VSCode, Cursor, JetBrains, v.v.)
- ✅ Hỗ trợ tất cả AI providers
- ✅ Transparent - không cần thay đổi workflow
- ✅ Privacy-focused - tất cả data local
- ✅ Native performance với Rust

---

## 🎯 Problem Statement

**Current Pain Points:**

Developers đang sử dụng AI coding assistants (GitHub Copilot, Cursor AI, Codeium, v.v.) phải đối mặt với:

1. **Chi phí cao**: Token costs cộng dồn nhanh chóng, đặc biệt khi làm việc với large codebases
2. **Duplicate requests**: IDE thường gửi nhiều requests giống nhau hoặc tương tự
3. **Inefficient prompts**: Prompts chứa nhiều whitespace, comments không cần thiết
4. **No visibility**: Không biết mình đang tốn bao nhiêu tokens/tiền
5. **Locked into IDE**: Mỗi IDE có cách riêng để manage API usage

**Target Solution:**

Một universal tool cho phép developers:
- Tự động tối ưu hóa API calls mà không cần thay đổi workflow
- Nhìn thấy rõ ràng token usage và savings
- Kiểm soát optimization strategies theo nhu cầu
- Hoạt động với bất kỳ IDE và AI provider nào

---

## 👥 Target Users

**Primary**: Individual developers đang sử dụng AI coding assistants

**Characteristics:**
- Sử dụng AI APIs thường xuyên (daily)
- Quan tâm đến chi phí và muốn optimize
- Comfortable với technical tools
- Làm việc trên Windows
- Value privacy và local control

**Use Cases:**
- Developer freelancer muốn giảm chi phí API cá nhân
- Students/hobbyists với budget giới hạn
- Professional developers muốn monitor và optimize usage
- Anyone curious về AI token usage patterns

---

## 🏗️ System Architecture

### High-Level Overview

SaveYourToken hoạt động như một **transparent proxy layer** giữa IDE và AI API providers:

```
┌─────────────────────────────────────────────────────────────┐
│                         IDEs                                 │
│     VSCode  │  Cursor  │  IntelliJ  │  Visual Studio        │
└──────────────────────────┬──────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────┐
│              SaveYourToken Proxy (127.0.0.1:8888)           │
│  ┌─────────────────────────────────────────────────────┐   │
│  │          Request Interceptor (HTTPS MITM)           │   │
│  └────────────────────┬────────────────────────────────┘   │
│                       ▼                                      │
│  ┌─────────────────────────────────────────────────────┐   │
│  │              Optimization Engine                     │   │
│  │  • Exact Cache Check                                │   │
│  │  • Semantic Cache (Embedding Similarity)            │   │
│  │  • Request Deduplication                            │   │
│  │  • Prompt Compression                               │   │
│  │  • Request Batching                                 │   │
│  └────────────────────┬────────────────────────────────┘   │
│                       ▼                                      │
│  ┌─────────────────────────────────────────────────────┐   │
│  │         Storage Layer (SQLite + LRU Cache)          │   │
│  └─────────────────────────────────────────────────────┘   │
│                       ▼                                      │
│  ┌─────────────────────────────────────────────────────┐   │
│  │       Forwarding Client (to actual APIs)            │   │
│  └─────────────────────────────────────────────────────┘   │
└──────────────────────────┬──────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────┐
│                   AI API Providers                           │
│  OpenAI  │  Anthropic  │  Google  │  Ollama  │  Custom     │
└─────────────────────────────────────────────────────────────┘

         ┌────────────────────────────────┐
         │   Desktop App UI (System Tray) │
         │    • Dashboard                  │
         │    • Settings                   │
         │    • Activity Monitor           │
         └────────────────────────────────┘
```

### Key Components

1. **Request Interceptor**: Bắt HTTPS requests từ IDE
2. **Optimization Engine**: Pipeline xử lý với multiple strategies
3. **Storage Layer**: SQLite database + in-memory cache
4. **Forwarding Client**: Gửi requests đến actual APIs
5. **Desktop UI**: Tauri app với React frontend
6. **System Tray**: Background monitoring và quick controls

---

## 🔌 Proxy Implementation Details

### HTTPS Interception (MITM)

**Certificate Authority Setup:**
- First-run: Tạo root CA certificate
- User install CA vào Windows Certificate Store (guided wizard)
- Proxy dùng CA để generate dynamic certificates cho mỗi domain

**Proxy Server Architecture:**

```rust
// Core Rust components
hyper::Server<TcpListener>
  ├── TLS Termination (rustls)
  ├── Request Parser
  │   └── Provider Detection (OpenAI, Anthropic, Google, etc.)
  ├── Optimization Pipeline
  │   ├── Cache Lookup
  │   ├── Semantic Search
  │   ├── Deduplication Check
  │   └── Prompt Compression
  ├── Response Handler
  │   └── Streaming Support
  └── Forwarding Client (reqwest)
```

**Request Flow:**

1. IDE sends: `https://api.openai.com/v1/chat/completions`
2. OS routes to proxy: `127.0.0.1:8888`
3. Proxy terminates TLS với dynamic cert
4. Parse request body (JSON):
   ```json
   {
     "model": "gpt-4",
     "messages": [...],
     "stream": true
   }
   ```
5. Run qua optimization pipeline
6. Forward đến actual API hoặc return cached response
7. Stream response về IDE

**System Proxy Configuration:**
- Auto-set Windows system proxy khi app start
- Restore original settings khi stop
- Support bypass rules cho local traffic

**API Provider Detection:**

```rust
fn detect_provider(host: &str) -> Provider {
    match host {
        "api.openai.com" => Provider::OpenAI,
        "api.anthropic.com" => Provider::Anthropic,
        "generativelanguage.googleapis.com" => Provider::Google,
        _ => Provider::Generic
    }
}
```

**Rust Crates:**
- `hyper` + `tokio`: Async HTTP server
- `rustls`: TLS implementation  
- `reqwest`: HTTP client
- `rcgen`: Certificate generation
- `serde_json`: JSON parsing

---

## ⚡ Optimization Strategies (Core Value)

Đây là **trái tim** của SaveYourToken. Mỗi request đi qua pipeline với 6 strategies:

### 1️⃣ Exact Caching

**Mechanism:**
```rust
let cache_key = sha256(prompt + model + params);
if let Some(cached) = cache.get(&cache_key) {
    return cached.response;
}
```

**Savings:** 100% tokens khi cache hit  
**Use Case:** Repeated identical queries  
**TTL:** Default 24 hours, configurable

---

### 2️⃣ Semantic Caching ⭐ Most Powerful

**Mechanism:**

1. Convert prompt → embedding vector (384 dims)
2. Search similar vectors với HNSW index
3. Nếu cosine similarity > threshold (0.95) → return cached

```rust
let embedding = model.encode(prompt); // all-MiniLM-L6-v2
let similar = index.search(&embedding, threshold=0.95);
if let Some(cached) = similar.first() {
    return cached.response;
}
```

**Savings:** 100% tokens cho semantically similar prompts  
**Example:**  
- "Fix this bug" ≈ "Debug this issue" → same cache  
- "Explain this function" ≈ "What does this code do" → same cache

**Implementation:**
- Embedding model: `all-MiniLM-L6-v2` (ONNX Runtime)
- Vector store: In-memory HNSW index
- Lookup time: <10ms

---

### 3️⃣ Request Deduplication

**Mechanism:**
```rust
let in_flight = Arc<RwLock<HashSet<RequestHash>>>;

if in_flight.contains(&request_hash) {
    // Wait for first request to complete
    return wait_for_result(request_hash).await;
}
```

**Savings:** Prevent wasted API calls  
**Use Case:** User spam clicks "regenerate"  
**Window:** 30 seconds dedup window

---

### 4️⃣ Prompt Compression

**Mechanism:**

```rust
fn compress_prompt(prompt: &str) -> String {
    prompt
        .lines()
        .map(|line| line.trim())           // Remove leading/trailing whitespace
        .filter(|line| !line.is_empty())   // Remove empty lines
        .collect::<Vec<_>>()
        .join("\n")
        // Optional: compress variable names in code
}
```

**Savings:** 10-30% tokens trên prompts dài  
**Use Case:** Code context với nhiều whitespace/comments  
**Safe Mode:** Chỉ compress khi confident

---

### 5️⃣ Response Streaming & Early Stop

**Mechanism:**

```rust
for chunk in response_stream {
    buffer.push(chunk);
    
    if detector.is_complete(&buffer) {
        // Detected complete code block or answer
        send_stop_signal().await;
        break;
    }
    
    forward_to_client(chunk).await;
}
```

**Savings:** 20-40% output tokens  
**Use Case:** AI viết code dài nhưng complete sớm  
**Risk:** Needs careful detection logic

---

### 6️⃣ Request Batching

**Mechanism:**

```rust
let batch_window = Duration::from_millis(100);
let queued_requests = collect_requests_in_window(batch_window);

if queued_requests.len() > 1 {
    let batch_request = combine_requests(queued_requests);
    let batch_response = forward(batch_request).await;
    split_and_route_responses(batch_response, queued_requests);
}
```

**Savings:** Reduce overhead, batch discounts  
**Use Case:** Multiple small autocomplete requests  
**Limitation:** Provider-dependent

---

### Pipeline Order

```
Request → Exact Cache → Semantic Cache → Dedup → Compression → Forward → Early Stop
```

### User Control

- Toggle mỗi strategy individually
- Adjustable thresholds
- **Safe Mode**: Chỉ dùng proven-safe optimizations
- **Aggressive Mode**: Maximum savings với acceptable risks

---

## 🎨 Desktop App UI/UX

### Main Dashboard Window

**Stats Cards:**
- Tokens Saved Today / Cost Savings / Cache Hit Rate
- Real-time updates, animated counters
- Click để xem detailed breakdown

**Activity Feed:**
- Live stream của tất cả requests đi qua proxy
- Color-coded status: 🟢 Cached | 🔵 Optimized | 🟡 Forwarded
- Click vào request để xem details (prompt, response, savings)

**Quick Controls:**
- Toggle switches cho từng optimization strategy
- Settings button → mở advanced config
- Stop Proxy button (prominent, red)

### System Tray Integration

**Icon States:**
- 🟢 Green: Running & saving tokens
- 🟡 Yellow: Running but low activity  
- 🔴 Red: Stopped
- 🔵 Blue: Updating cache

**Right-Click Menu:**
- Open Dashboard
- Start/Stop Proxy
- Today's Savings (quick view)
- Settings
- Exit

### User Workflows

**First-Time Setup:**
1. Launch app → Welcome wizard
2. Install CA certificate (one-click, guided)
3. Choose optimization preset (Safe/Balanced/Aggressive)
4. Start proxy → Minimize to tray

**Daily Usage:**
1. App runs in background
2. Occasionally check dashboard
3. Adjust strategies if needed
4. Auto-starts with Windows

**Settings Window Tabs:**
- **General**: Auto-start, theme, notifications
- **Optimization**: Enable/disable strategies, thresholds
- **Providers**: API keys (for cost calculation), custom providers
- **Cache**: Size limits, TTL, clear cache button
- **Advanced**: Proxy port, bypass rules, debug logs

### Notifications

Toast notifications:
- 🎉 "Saved 1,000 tokens today!"
- ⚠️ "Cache 90% full"
- 🔄 "New version available"

### Tech Stack (Frontend)

- React + TypeScript
- TailwindCSS
- Zustand (state management)
- Recharts (visualization)
- React Query (server state)
- Tauri IPC

---

## 💾 Data Storage & Cache Strategy

### Database Schema (SQLite)

```sql
-- Cache entries
CREATE TABLE prompt_cache (
  id INTEGER PRIMARY KEY,
  prompt_hash TEXT UNIQUE,
  prompt_embedding BLOB,
  prompt TEXT,
  response TEXT,
  model TEXT,
  provider TEXT,
  tokens_saved INTEGER,
  cost_saved REAL,
  hit_count INTEGER DEFAULT 1,
  created_at INTEGER,
  last_used_at INTEGER,
  ttl INTEGER
);

-- Request logs
CREATE TABLE request_log (
  id INTEGER PRIMARY KEY,
  timestamp INTEGER,
  provider TEXT,
  model TEXT,
  prompt_tokens INTEGER,
  completion_tokens INTEGER,
  optimization_applied TEXT,
  cache_hit BOOLEAN,
  cost REAL,
  cost_saved REAL,
  latency_ms INTEGER
);

-- Settings
CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT
);

-- Providers
CREATE TABLE providers (
  id INTEGER PRIMARY KEY,
  name TEXT UNIQUE,
  base_url TEXT,
  auth_type TEXT,
  enabled BOOLEAN DEFAULT 1
);
```

### Two-Tier Caching

**1. Hot Cache (In-Memory):**
- LRU cache với limit 1,000 entries
- Embeddings loaded trong HNSW index
- Sub-millisecond lookup
- Rebuilt từ SQLite on startup

**2. Cold Cache (SQLite):**
- Persistent storage
- Query khi not in hot cache
- Background sync every 30s

### Cache Invalidation

- **TTL-based**: Auto-delete sau TTL expires (default 7 days)
- **LRU eviction**: Remove least-used khi cache full
- **Manual clear**: User button in settings
- **Smart cleanup**: Daily background task

### Storage Limits

- Default max: 1GB
- User configurable: 100MB - 10GB
- Warning at 90% full
- Auto-cleanup at 95%

### Vector Search (Semantic Cache)

**Embedding Model:**
- Model: `all-MiniLM-L6-v2` (ONNX)
- Dimensions: 384
- Model size: ~22MB
- Inference: ~5ms per prompt

**HNSW Index:**
- Fast approximate nearest neighbor
- Rust crate: `hnsw_rs`
- Similarity threshold: 0.95 (adjustable)

### Data Privacy

- ✅ Local storage only
- ✅ No telemetry
- ✅ Optional encryption at rest
- ✅ Clear on uninstall option

---

## 🛡️ Error Handling & Edge Cases

### Critical Scenarios

**1. Proxy Crash:**
- Watchdog process monitors health
- Auto-restart (max 3 attempts)
- Fallback: Disable system proxy
- Alert user

**2. Certificate Issues:**
- Monitor TLS failures
- Guide re-installation
- Offer cert regeneration

**3. Cache Corruption:**
- Integrity check on startup
- Restore from daily backup
- Rebuild if needed

**4. API Provider Changes:**
- Parse error detection
- Graceful degradation
- Forward without optimization
- Log for debugging

**5. Memory Issues:**
- Monitor usage
- Dynamic LRU adjustment
- Alert at 500MB

**6. Network Failures:**
- Retry with exponential backoff
- Return cached (even if expired)
- Clear error messages

**7. Model Mismatch:**
- Cache key includes model
- Exact match only
- Optional fallback

**8. Concurrent Requests:**
- Track in-flight requests
- First processes, others wait
- Share result

### Logging

- **Levels**: ERROR, WARN, INFO, DEBUG
- **Location**: `%APPDATA%/SaveYourToken/logs/`
- **Rotation**: Daily, keep 7 days
- **Export**: Settings button
- **Debug Mode**: Verbose logging

---

## 🔧 Tech Stack Summary

### Backend (Rust)

| Category | Library | Purpose |
|----------|---------|---------|
| Framework | `tauri` | Desktop app |
| Async | `tokio` | Runtime |
| HTTP Server | `hyper` | Proxy |
| TLS | `rustls` | Termination |
| Certificates | `rcgen` | Generation |
| HTTP Client | `reqwest` | Forwarding |
| Database | `sqlx` | SQLite ORM |
| Serialization | `serde` | JSON |
| Vector Search | `hnsw_rs` | Similarity |
| ML | `ort` | ONNX Runtime |
| Hashing | `sha2` | Cache keys |
| Errors | `thiserror` | Handling |

### Frontend (Tauri)

| Category | Library | Purpose |
|----------|---------|---------|
| Framework | React | UI |
| Language | TypeScript | Type safety |
| Styling | TailwindCSS | CSS |
| State | Zustand | Global state |
| Server State | React Query | Async |
| Charts | Recharts | Visualization |
| Build | Vite | Bundling |

---

## 🎯 MVP Scope (v1.0)

### ✅ In Scope

**Core:**
- [x] HTTPS proxy với MITM
- [x] CA certificate setup
- [x] Exact caching
- [x] Semantic caching
- [x] Deduplication
- [x] Basic compression

**UI:**
- [x] System tray
- [x] Dashboard với stats
- [x] Activity feed
- [x] Quick toggles
- [x] Settings

**Providers:**
- [x] OpenAI
- [x] Anthropic
- [x] Google Gemini
- [x] Generic template

**Storage:**
- [x] SQLite cache
- [x] Request logs
- [x] Analytics

**Quality:**
- [x] Error handling
- [x] Logging
- [x] Auto-restart

### 🔮 Out of Scope

**v1.1:**
- [ ] Advanced compression
- [ ] Early stop
- [ ] Batching
- [ ] Custom rules

**v1.2:**
- [ ] Detailed analytics
- [ ] Export reports
- [ ] Cost breakdown
- [ ] Themes

**v2.0:**
- [ ] Local LLMs
- [ ] Multiple profiles
- [ ] Cloud sync
- [ ] Browser extension
- [ ] Team features

**Future:**
- [ ] macOS/Linux
- [ ] CLI
- [ ] Plugins
- [ ] Cloud backup

---

## 📊 Performance Targets

| Metric | Target |
|--------|--------|
| Proxy Latency | < 10ms |
| Semantic Search | < 50ms |
| Cache Hit Rate | > 60% |
| Memory (Idle) | < 200MB |
| Memory (Active) | < 500MB |
| Startup Time | < 3s |
| Token Savings | > 40% |

---

## 🧪 Testing Strategy

### Unit Tests
- Backend components (80% coverage)
- Optimization logic
- Cache operations
- Request parsing

### Integration Tests
- Proxy flow E2E
- Database operations
- Tauri IPC

### Manual Testing
- Real IDE integration
- Multiple providers
- Error scenarios
- UI/UX flows

### Beta Testing
- Internal: 2 weeks
- Private beta: 10-20 devs
- Metrics: Savings, bugs, UX

---

## 🔒 Security

- Root CA generated locally
- Private key secured
- All data stays local
- No telemetry
- Optional encryption
- API keys encrypted (DPAPI)
- Certificate pinning
- Domain bypass rules

---

## 📚 References

### Generated Assets
- Architecture diagram: `architecture_overview_1781265759158.png`
- UI mockup: `desktop_app_ui_1781265931186.png`

### Technologies
- [Tauri](https://tauri.app/)
- [Rust](https://www.rust-lang.org/)
- [ONNX Runtime](https://onnxruntime.ai/)
- [all-MiniLM-L6-v2](https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2)
- [HNSW](https://github.com/nmslib/hnswlib)

---

## ✅ Success Criteria

**Technical:**
- ✅ 99%+ request interception
- ✅ >0.90 semantic precision
- ✅ >40% token savings
- ✅ No IDE performance impact

**UX:**
- ✅ <2min setup
- ✅ Responsive & lightweight
- ✅ Clear savings visibility
- ✅ No crashes in beta

**Business:**
- ✅ 80%+ positive beta feedback
- ✅ Clear value demonstration
- ✅ Foundation for expansion

---

**End of Design Document**

*Next Steps: Implementation Planning → Development → Testing → Beta Launch*
