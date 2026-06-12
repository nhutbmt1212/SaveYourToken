pub mod google;
pub mod openai;
pub mod anthropic;

pub use google::GoogleAdapter;
pub use openai::OpenAIAdapter;
pub use anthropic::AnthropicAdapter;

use anyhow::Result;

#[derive(Debug, Clone)]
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
