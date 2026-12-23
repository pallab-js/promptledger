-- PromptLedger schema
-- Applied via include_str! in src/db/migrations.rs

CREATE TABLE IF NOT EXISTS prompts (
  id           TEXT PRIMARY KEY,
  title        TEXT NOT NULL,
  content      TEXT NOT NULL,
  variables    TEXT NOT NULL DEFAULT '[]',
  created_at   TEXT NOT NULL,
  updated_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS runs (
  id           TEXT PRIMARY KEY,
  prompt_id    TEXT NOT NULL,
  endpoint_id  TEXT NOT NULL,
  model        TEXT NOT NULL,
  params       TEXT NOT NULL DEFAULT '{}',
  output       TEXT NOT NULL,
  latency_ms   INTEGER NOT NULL,
  provider     TEXT NOT NULL DEFAULT 'unknown',
  prompt_tokens INTEGER NOT NULL DEFAULT 0,
  completion_tokens INTEGER NOT NULL DEFAULT 0,
  ttft_ms      INTEGER NOT NULL DEFAULT 0,
  cost_usd     REAL NOT NULL DEFAULT 0,
  redacted_count INTEGER NOT NULL DEFAULT 0,
  created_at   TEXT NOT NULL,
  FOREIGN KEY (prompt_id) REFERENCES prompts(id),
  FOREIGN KEY (endpoint_id) REFERENCES endpoints(id)
);

CREATE TABLE IF NOT EXISTS evaluations (
  id               TEXT PRIMARY KEY,
  run_id           TEXT NOT NULL,
  comparison_run_id TEXT,
  rubric           TEXT NOT NULL,
  verdict          TEXT,
  rubric_notes     TEXT NOT NULL DEFAULT '',
  tags             TEXT NOT NULL DEFAULT '[]',
  created_at       TEXT NOT NULL,
  FOREIGN KEY (run_id) REFERENCES runs(id)
);

CREATE TABLE IF NOT EXISTS endpoints (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  provider     TEXT NOT NULL,
  base_url     TEXT NOT NULL,
  api_key_env  TEXT NOT NULL,
  default_model TEXT NOT NULL,
  is_active    INTEGER NOT NULL DEFAULT 1,
  created_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_runs_prompt_id ON runs(prompt_id);
CREATE INDEX IF NOT EXISTS idx_runs_created_at ON runs(created_at);
CREATE INDEX IF NOT EXISTS idx_evaluations_run_id ON evaluations(run_id);
CREATE INDEX IF NOT EXISTS idx_endpoints_active ON endpoints(is_active);

CREATE TABLE IF NOT EXISTS suites (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  description  TEXT NOT NULL DEFAULT '',
  tags         TEXT NOT NULL DEFAULT '[]',
  created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS suite_runs (
  suite_id     TEXT NOT NULL REFERENCES suites(id) ON DELETE CASCADE,
  run_id       TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  PRIMARY KEY (suite_id, run_id)
);

CREATE INDEX IF NOT EXISTS idx_suite_runs_run_id ON suite_runs(run_id);
