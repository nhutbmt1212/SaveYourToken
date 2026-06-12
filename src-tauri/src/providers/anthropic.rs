use super::{ProviderAdapter, UsageStats};
use anyhow::{Result, anyhow};
use serde_json::Value;

pub struct AnthropicAdapter;

impl ProviderAdapter for AnthropicAdapter {
    fn parse_request(&self, _path: &str, body: &[u8]) -> Result<(String, String)> {
        let json: Value = serde_json::from_slice(body)?;
        
        // Extract model from request
        let model = json["model"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing model field"))?
            .to_string();
        
        // Extract prompt from system + messages
        let mut prompt_parts = Vec::new();
        
        // Include system prompt if present
        if let Some(system) = json["system"].as_str() {
            prompt_parts.push(system.to_string());
        }
        
        // Extract messages
        let messages = json["messages"]
            .as_array()
            .ok_or_else(|| anyhow!("Missing messages field"))?;
        
        for msg in messages {
            if let Some(content) = msg["content"].as_str() {
                prompt_parts.push(content.to_string());
            } else if let Some(content_array) = msg["content"].as_array() {
                // Anthropic supports content blocks
                for block in content_array {
                    if block["type"].as_str() == Some("text") {
                        if let Some(text) = block["text"].as_str() {
                            prompt_parts.push(text.to_string());
                        }
                    }
                }
            }
        }
        
        let prompt = prompt_parts.join("\n");
        
        if prompt.is_empty() {
            return Err(anyhow!("Empty prompt"));
        }
        
        Ok((prompt, model))
    }
    
    fn parse_response(&self, body: &[u8]) -> Result<(String, UsageStats)> {
        let json: Value = serde_json::from_slice(body)?;
        
        // Extract response text from content blocks
        let content = json["content"]
            .as_array()
            .ok_or_else(|| anyhow!("Missing content field"))?;
        
        let mut response_parts = Vec::new();
        for block in content {
            if block["type"].as_str() == Some("text") {
                if let Some(text) = block["text"].as_str() {
                    response_parts.push(text);
                }
            }
        }
        
        let response_text = response_parts.join("\n");
        
        if response_text.is_empty() {
            return Err(anyhow!("Empty response content"));
        }
        
        // Extract usage stats
        let usage = &json["usage"];
        let prompt_tokens = usage["input_tokens"]
            .as_i64()
            .ok_or_else(|| anyhow!("Missing input_tokens"))?;
        let completion_tokens = usage["output_tokens"]
            .as_i64()
            .ok_or_else(|| anyhow!("Missing output_tokens"))?;
        
        Ok((response_text, UsageStats {
            prompt_tokens,
            completion_tokens,
            cost: 0.0, // Will be calculated by adapter
        }))
    }
    
    fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64 {
        // Anthropic pricing (per 1M tokens as of 2024)
        let (input_price, output_price) = match model {
            // Claude 3 Opus
            m if m.contains("opus") => (15.0, 75.0),
            // Claude 3.5 Sonnet / Claude 3 Sonnet
            m if m.contains("sonnet") => (3.0, 15.0),
            // Claude 3 Haiku
            m if m.contains("haiku") => (0.25, 1.25),
            // Default to Sonnet pricing
            _ => (3.0, 15.0),
        };
        
        let input_cost = (prompt_tokens as f64 / 1_000_000.0) * input_price;
        let output_cost = (completion_tokens as f64 / 1_000_000.0) * output_price;
        
        input_cost + output_cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_anthropic_request() {
        let adapter = AnthropicAdapter;
        let body = br#"{
            "model": "claude-3-5-sonnet-20241022",
            "system": "You are a helpful assistant.",
            "messages": [
                {"role": "user", "content": "Hello, Claude!"}
            ]
        }"#;
        
        let result = adapter.parse_request("/v1/messages", body);
        assert!(result.is_ok());
        
        let (prompt, model) = result.unwrap();
        assert_eq!(model, "claude-3-5-sonnet-20241022");
        assert!(prompt.contains("You are a helpful assistant."));
        assert!(prompt.contains("Hello, Claude!"));
    }
    
    #[test]
    fn test_parse_anthropic_content_blocks() {
        let adapter = AnthropicAdapter;
        let body = br#"{
            "model": "claude-3-haiku-20240307",
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {"type": "text", "text": "Hello via content block!"}
                    ]
                }
            ]
        }"#;
        
        let result = adapter.parse_request("/v1/messages", body);
        assert!(result.is_ok());
        
        let (prompt, model) = result.unwrap();
        assert_eq!(model, "claude-3-haiku-20240307");
        assert!(prompt.contains("Hello via content block!"));
    }
    
    #[test]
    fn test_parse_anthropic_response() {
        let adapter = AnthropicAdapter;
        let body = br#"{
            "content": [
                {"type": "text", "text": "Hello! How can I help?"}
            ],
            "usage": {
                "input_tokens": 25,
                "output_tokens": 12
            }
        }"#;
        
        let result = adapter.parse_response(body);
        assert!(result.is_ok());
        
        let (response, usage) = result.unwrap();
        assert_eq!(response, "Hello! How can I help?");
        assert_eq!(usage.prompt_tokens, 25);
        assert_eq!(usage.completion_tokens, 12);
    }
    
    #[test]
    fn test_calculate_cost() {
        let adapter = AnthropicAdapter;
        
        // Test Opus pricing
        let opus_cost = adapter.calculate_cost("claude-3-opus-20240229", 1000, 500);
        assert!(opus_cost > 0.0);
        
        // Test Haiku pricing (should be cheaper)
        let haiku_cost = adapter.calculate_cost("claude-3-haiku-20240307", 1000, 500);
        assert!(haiku_cost < opus_cost);
    }
}
