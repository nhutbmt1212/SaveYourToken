use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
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

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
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
