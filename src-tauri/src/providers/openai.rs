use super::{ProviderAdapter, UsageStats};
use anyhow::{Result, anyhow};
use serde_json::Value;

pub struct OpenAiAdapter;

impl ProviderAdapter for OpenAiAdapter {
    fn parse_request(&self, _path: &str, body: &[u8]) -> Result<(String, String)> {
        let json: Value = serde_json::from_slice(body)?;
        
        // Extract model from request
        let model = json["model"]
            .as_str()
            .ok_or_else(|| anyhow!("Missing model field"))?
            .to_string();
        
        // Extract prompt from messages array
        let messages = json["messages"]
            .as_array()
            .ok_or_else(|| anyhow!("Missing messages field"))?;
        
        // Concatenate all message content as prompt
        let mut prompt_parts = Vec::new();
        for msg in messages {
            if let Some(content) = msg["content"].as_str() {
                prompt_parts.push(content);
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
        
        // Extract response text from choices
        let choices = json["choices"]
            .as_array()
            .ok_or_else(|| anyhow!("Missing choices field"))?;
        
        let response_text = choices
            .get(0)
            .and_then(|c| c["message"]["content"].as_str())
            .ok_or_else(|| anyhow!("Missing response content"))?
            .to_string();
        
        // Extract usage stats
        let usage = &json["usage"];
        let prompt_tokens = usage["prompt_tokens"]
            .as_i64()
            .ok_or_else(|| anyhow!("Missing prompt_tokens"))?;
        let completion_tokens = usage["completion_tokens"]
            .as_i64()
            .ok_or_else(|| anyhow!("Missing completion_tokens"))?;
        
        Ok((response_text, UsageStats {
            prompt_tokens,
            completion_tokens,
            cost: 0.0, // Will be calculated by adapter
        }))
    }
    
    fn calculate_cost(&self, model: &str, prompt_tokens: i64, completion_tokens: i64) -> f64 {
        // OpenAI pricing (per 1M tokens as of 2024)
        let (input_price, output_price) = match model {
            // GPT-4 Turbo
            m if m.starts_with("gpt-4-turbo") => (10.0, 30.0),
            // GPT-4
            m if m.starts_with("gpt-4") => (30.0, 60.0),
            // GPT-3.5 Turbo
            m if m.starts_with("gpt-3.5-turbo") => (0.5, 1.5),
            // GPT-4o
            m if m.starts_with("gpt-4o") => (5.0, 15.0),
            // Default to GPT-3.5 pricing
            _ => (0.5, 1.5),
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
    fn test_parse_openai_request() {
        let adapter = OpenAiAdapter;
        let body = br#"{
            "model": "gpt-4",
            "messages": [
                {"role": "system", "content": "You are a helpful assistant."},
                {"role": "user", "content": "Hello, world!"}
            ]
        }"#;
        
        let result = adapter.parse_request("/v1/chat/completions", body);
        assert!(result.is_ok());
        
        let (prompt, model) = result.unwrap();
        assert_eq!(model, "gpt-4");
        assert!(prompt.contains("You are a helpful assistant."));
        assert!(prompt.contains("Hello, world!"));
    }
    
    #[test]
    fn test_parse_openai_response() {
        let adapter = OpenAiAdapter;
        let body = br#"{
            "choices": [
                {
                    "message": {
                        "role": "assistant",
                        "content": "Hello! How can I help you?"
                    }
                }
            ],
            "usage": {
                "prompt_tokens": 20,
                "completion_tokens": 10
            }
        }"#;
        
        let result = adapter.parse_response(body);
        assert!(result.is_ok());
        
        let (response, usage) = result.unwrap();
        assert_eq!(response, "Hello! How can I help you?");
        assert_eq!(usage.prompt_tokens, 20);
        assert_eq!(usage.completion_tokens, 10);
    }
    
    #[test]
    fn test_calculate_cost() {
        let adapter = OpenAiAdapter;
        
        // Test GPT-4 pricing
        let cost = adapter.calculate_cost("gpt-4", 1000, 500);
        assert!(cost > 0.0);
        
        // Test GPT-3.5 pricing (should be cheaper)
        let cost_35 = adapter.calculate_cost("gpt-3.5-turbo", 1000, 500);
        assert!(cost_35 < cost);
    }
}
