use sqlx::{SqlitePool, sqlite::SqlitePoolOptions, Row};
use anyhow::Result;
use std::path::PathBuf;
use crate::storage::models::*;

pub struct Database {
    pool: SqlitePool,
}

impl Database {
    pub async fn new(db_path: PathBuf) -> Result<Self> {
        let db_url = format!("sqlite:///{}", db_path.to_string_lossy().replace('\\', "/"));
        
        // Ensure the SQLite database file is created if missing
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&db_url)
            .await?;
        
        // Run migrations
        sqlx::query(include_str!("../../../migrations/001_initial_schema.sql"))
            .execute(&pool)
            .await?;
        
        Ok(Self { pool })
    }
    
    pub async fn insert_cache(&self, entry: &CacheEntry) -> Result<i64> {
        let row = sqlx::query(
            "INSERT INTO prompt_cache 
            (prompt_hash, prompt, response, model, provider, tokens_saved, cost_saved, hit_count, created_at, last_used_at, ttl)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING id"
        )
        .bind(&entry.prompt_hash)
        .bind(&entry.prompt)
        .bind(&entry.response)
        .bind(&entry.model)
        .bind(&entry.provider)
        .bind(entry.tokens_saved)
        .bind(entry.cost_saved)
        .bind(entry.hit_count)
        .bind(entry.created_at)
        .bind(entry.last_used_at)
        .bind(entry.ttl)
        .fetch_one(&self.pool)
        .await?;
        
        let id: i64 = row.get(0);
        Ok(id)
    }
    
    pub async fn get_cache_by_hash(&self, hash: &str) -> Result<Option<CacheEntry>> {
        let entry = sqlx::query_as::<_, CacheEntry>(
            "SELECT id, prompt_hash, prompt, response, model, provider, tokens_saved, cost_saved, hit_count, created_at, last_used_at, ttl 
             FROM prompt_cache WHERE prompt_hash = ?"
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?;
        
        Ok(entry)
    }
    
    pub async fn insert_request_log(&self, log: &RequestLog) -> Result<i64> {
        let row = sqlx::query(
            "INSERT INTO request_log 
            (timestamp, provider, model, prompt_tokens, completion_tokens, cache_hit, cost, cost_saved)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            RETURNING id"
        )
        .bind(log.timestamp)
        .bind(&log.provider)
        .bind(&log.model)
        .bind(log.prompt_tokens)
        .bind(log.completion_tokens)
        .bind(log.cache_hit)
        .bind(log.cost)
        .bind(log.cost_saved)
        .fetch_one(&self.pool)
        .await?;
        
        let id: i64 = row.get(0);
        Ok(id)
    }
}
