use super::{ProviderAdapter, UsageStats};
use anyhow::{anyhow, Result};
use serde_json::Value;

pub struct GoogleAdapter;

impl ProviderAdapter for GoogleAdapter {
    fn parse_request(&self, path: &str, body: &[u8]) -> Result<(String, String)> {
        let val: Value = serde_json::from_slice(body)?;

        let contents = val
            .get("contents")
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
            let message = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown Google API error");
            return Err(anyhow!("Google API error: {}", message));
        }

        let candidates = val
            .get("candidates")
            .and_then(|c| c.as_array())
            .ok_or_else(|| anyhow!("Missing candidates in Google response"))?;

        let mut text = String::new();
        for candidate in candidates {
            if let Some(parts) = candidate
                .get("content")
                .and_then(|c| c.get("parts"))
                .and_then(|p| p.as_array())
            {
                for part in parts {
                    if let Some(t) = part.get("text").and_then(|t| t.as_str()) {
                        text.push_str(t);
                    }
                }
            }
        }

        let usage = val.get("usageMetadata");
        let prompt_tokens = usage
            .and_then(|u| u.get("promptTokenCount"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let completion_tokens = usage
            .and_then(|u| u.get("candidatesTokenCount"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        let cost = self.calculate_cost("gemini-1.5-flash", prompt_tokens, completion_tokens);

        Ok((
            text,
            UsageStats {
                prompt_tokens,
                completion_tokens,
                cost,
            },
        ))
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
