use sha2::{Sha256, Digest};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use crate::storage::{CacheEntry, Database, RequestLog};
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
        format!("{:x}", hasher.finalize())
    }
    
    pub async fn get(&self, prompt: &str, model: &str) -> Result<Option<CacheEntry>> {
        let hash = self.hash_prompt(prompt, model);
        
        // Check hot cache first
        {
            let cache = self.hot_cache.read().unwrap();
            if let Some(entry) = cache.get(&hash) {
                tracing::info!("Cache HIT (hot): {}", &hash[..8]);
                return Ok(Some(entry.clone()));
            }
        }
        
        // Check database
        if let Some(entry) = self.db.get_cache_by_hash(&hash).await? {
            tracing::info!("Cache HIT (cold): {}", &hash[..8]);
            
            // Promote to hot cache
            {
                let mut cache = self.hot_cache.write().unwrap();
                cache.insert(hash.clone(), entry.clone());
            }
            
            return Ok(Some(entry));
        }
        
        tracing::info!("Cache MISS: {}", &hash[..8]);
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
        
        tracing::info!("Cache PUT: {}", &prompt[..50.min(prompt.len())]);
        Ok(())
    }

    pub async fn log_request(&self, log: &RequestLog) -> Result<()> {
        self.db.insert_request_log(log).await?;
        Ok(())
    }
}
