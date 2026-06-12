CREATE TABLE IF NOT EXISTS prompt_cache (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  prompt_hash TEXT UNIQUE NOT NULL,
  prompt TEXT NOT NULL,
  response TEXT NOT NULL,
  model TEXT NOT NULL,
  provider TEXT NOT NULL,
  tokens_saved INTEGER DEFAULT 0,
  cost_saved REAL DEFAULT 0.0,
  hit_count INTEGER DEFAULT 1,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL,
  ttl INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_prompt_hash ON prompt_cache(prompt_hash);
CREATE INDEX IF NOT EXISTS idx_last_used ON prompt_cache(last_used_at);

CREATE TABLE IF NOT EXISTS request_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  timestamp INTEGER NOT NULL,
  provider TEXT NOT NULL,
  model TEXT NOT NULL,
  prompt_tokens INTEGER NOT NULL,
  completion_tokens INTEGER NOT NULL,
  cache_hit BOOLEAN NOT NULL,
  cost REAL NOT NULL,
  cost_saved REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_timestamp ON request_log(timestamp);
