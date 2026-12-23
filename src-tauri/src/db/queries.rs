use chrono::Utc;
use rusqlite::{params, Connection, Row};
use serde::Serialize;
use serde_json;
use uuid::Uuid;

use crate::commands::{Evaluation, Prompt, Run};

pub fn prompt_create(conn: &Connection, title: &str, content: &str) -> rusqlite::Result<Prompt> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO prompts (id,title,content,variables,created_at,updated_at) VALUES (?1,?2,?3,'[]',?4,?4)",
        params![id, title, content, now],
    )?;
    prompt_get(conn, &id)?.ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)
}

pub fn prompt_list(conn: &Connection) -> rusqlite::Result<Vec<Prompt>> {
    let mut stmt = conn.prepare(
        "SELECT id,title,content,variables,created_at,updated_at FROM prompts ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], map_prompt)?;
    rows.collect()
}

pub fn prompt_get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Prompt>> {
    let mut stmt = conn.prepare(
        "SELECT id,title,content,variables,created_at,updated_at FROM prompts WHERE id=?1",
    )?;
    let mut rows = stmt.query(params![id])?;
    match rows.next()? {
        Some(r) => Ok(Some(map_prompt(r)?)),
        None => Ok(None),
    }
}

pub fn prompt_delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM prompts WHERE id=?1", params![id])?;
    Ok(())
}

pub fn run_create(
    conn: &Connection,
    prompt_id: &str,
    endpoint_id: &str,
    model: &str,
    params: &str,
    output: &str,
    latency_ms: i64,
) -> rusqlite::Result<Run> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO runs (id,prompt_id,endpoint_id,model,params,output,latency_ms,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id, prompt_id, endpoint_id, model, params, output, latency_ms, now],
    )?;
    run_get(conn, &id)?.ok_or_else(|| rusqlite::Error::QueryReturnedNoRows)
}

pub fn run_list(conn: &Connection, prompt_id: Option<&str>) -> rusqlite::Result<Vec<Run>> {
    if let Some(pid) = prompt_id {
        let mut stmt = conn.prepare(
            "SELECT id,prompt_id,endpoint_id,model,params,output,latency_ms,provider,prompt_tokens,completion_tokens,ttft_ms,cost_usd,redacted_count,created_at FROM runs WHERE prompt_id=?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![pid], map_run)?;
        rows.collect()
    } else {
        let mut stmt = conn.prepare(
            "SELECT id,prompt_id,endpoint_id,model,params,output,latency_ms,provider,prompt_tokens,completion_tokens,ttft_ms,cost_usd,redacted_count,created_at FROM runs ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], map_run)?;
        rows.collect()
    }
}

pub struct NewRun<'a> {
  pub prompt_id: Option<&'a str>,
  pub endpoint_id: Option<&'a str>,
  pub model: &'a str,
  pub provider: &'a str,
  pub params: &'a str,
  pub output: &'a str,
  pub latency_ms: i64,
  pub prompt_tokens: u64,
  pub completion_tokens: u64,
  pub ttft_ms: u64,
  pub cost_usd: f64,
  pub redacted_count: usize,
}

pub fn run_create_full(conn: &Connection, input: NewRun<'_>) -> rusqlite::Result<Run> {
  let (prompt_id, endpoint_id, standalone) = match (input.prompt_id, input.endpoint_id) {
    (Some(prompt_id), Some(endpoint_id)) => (prompt_id, endpoint_id, false),
    _ => ("", "", true),
  };
  if standalone {
    conn.execute("PRAGMA foreign_keys = OFF", [])?;
    let result = insert_run(conn, prompt_id, endpoint_id, &input);
    let _ = conn.execute("PRAGMA foreign_keys = ON", []);
    result
  } else {
    insert_run(conn, prompt_id, endpoint_id, &input)
  }
}

fn insert_run(
  conn: &Connection,
  prompt_id: &str,
  endpoint_id: &str,
  input: &NewRun<'_>,
) -> rusqlite::Result<Run> {
  let id = Uuid::new_v4().to_string();
  let now = Utc::now().to_rfc3339();
  conn.execute(
    "INSERT INTO runs (id,prompt_id,endpoint_id,model,params,output,latency_ms,provider,prompt_tokens,completion_tokens,ttft_ms,cost_usd,redacted_count,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
    params![
      id,
      prompt_id,
      endpoint_id,
      input.model,
      input.provider,
      input.params,
      input.output,
      input.latency_ms,
      input.prompt_tokens as i64,
      input.completion_tokens as i64,
      input.ttft_ms as i64,
      input.cost_usd,
      input.redacted_count as i64,
      now
    ],
  )?;
  match run_get(conn, &id)? {
    Some(run) => Ok(run),
    None => Err(rusqlite::Error::QueryReturnedNoRows),
  }
}

fn run_get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Run>> {
    let mut stmt = conn.prepare(
        "SELECT id,prompt_id,endpoint_id,model,params,output,latency_ms,provider,prompt_tokens,completion_tokens,ttft_ms,cost_usd,redacted_count,created_at FROM runs WHERE id=?1",
    )?;
    let mut rows = stmt.query(params![id])?;
    match rows.next()? {
        Some(r) => Ok(Some(map_run(r)?)),
        None => Ok(None),
    }
}

fn map_prompt(row: &Row<'_>) -> rusqlite::Result<Prompt> {
    Ok(Prompt {
        id: row.get(0)?,
        title: row.get(1)?,
        content: row.get(2)?,
        variables: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_run(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get(0)?,
        prompt_id: row.get(1)?,
        endpoint_id: row.get(2)?,
        model: row.get(3)?,
        params: row.get(4)?,
        output: row.get(5)?,
        latency_ms: row.get(6)?,
        provider: row.get(7)?,
        prompt_tokens: row.get(8)?,
        completion_tokens: row.get(9)?,
        ttft_ms: row.get(10)?,
        cost_usd: row.get(11)?,
        redacted_count: row.get(12)?,
        created_at: row.get(13)?,
    })
}


pub struct NewEvaluation<'a> {
  pub run_id: &'a str,
  pub comparison_run_id: Option<&'a str>,
  pub rubric: &'a str,
  pub verdict: Option<&'a str>,
  pub rubric_notes: &'a str,
  pub tags: &'a str,
}

pub fn evaluation_create(
  conn: &Connection,
  input: NewEvaluation<'_>,
) -> rusqlite::Result<Evaluation> {
  let id = Uuid::new_v4().to_string();
  let now = Utc::now().to_rfc3339();
  conn.execute(
    "INSERT INTO evaluations (id,run_id,comparison_run_id,rubric,verdict,rubric_notes,tags,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
    params![id, input.run_id, input.comparison_run_id, input.rubric, input.verdict, input.rubric_notes, input.tags, now],
  )?;
  evaluation_get(conn, &id).map(|e| e.expect("just inserted"))
}

pub fn evaluation_list(conn: &Connection, run_id: &str) -> rusqlite::Result<Vec<Evaluation>> {
  let mut stmt = conn.prepare(
    "SELECT id,run_id,comparison_run_id,rubric,verdict,rubric_notes,tags,created_at FROM evaluations WHERE run_id=?1 ORDER BY created_at DESC",
  )?;
  let rows = stmt.query_map(params![run_id], map_evaluation)?;
  rows.collect()
}

pub fn evaluation_get(conn: &Connection, id: &str) -> rusqlite::Result<Option<Evaluation>> {
  let mut stmt = conn.prepare(
    "SELECT id,run_id,comparison_run_id,rubric,verdict,rubric_notes,tags,created_at FROM evaluations WHERE id=?1",
  )?;
  let mut rows = stmt.query(params![id])?;
  match rows.next()? {
    Some(r) => Ok(Some(map_evaluation(r)?)),
    None => Ok(None),
  }
}

pub fn evaluation_delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
  conn.execute("DELETE FROM evaluations WHERE id=?1", params![id])?;
  Ok(())
}

fn map_evaluation(row: &Row<'_>) -> rusqlite::Result<Evaluation> {
  let tags_raw: String = row.get(6)?;
  Ok(Evaluation {
    id: row.get(0)?,
    run_id: row.get(1)?,
    comparison_run_id: row.get(2)?,
    rubric: row.get(3)?,
    verdict: row.get(4)?,
    rubric_notes: row.get(5)?,
    tags: serde_json::from_str(&tags_raw).map_err(|e| rusqlite::Error::InvalidColumnType(6, e.to_string(), rusqlite::types::Type::Text))?,
    created_at: row.get(7)?,
  })
}

#[derive(Debug, Clone, Serialize)]
pub struct Endpoint {
  pub id: String,
  pub name: String,
  pub provider: String,
  pub base_url: String,
  pub api_key_env: String,
  pub default_model: String,
  pub is_active: bool,
  pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suite {
  pub id: String,
  pub name: String,
  pub description: String,
  pub tags: Vec<String>,
  pub created_at: String,
  pub run_count: usize,
}

#[derive(Debug, Serialize)]
pub struct FixtureSummary {
  pub prompts: usize,
  pub runs: usize,
  pub suites: usize,
}

pub struct NewPromptRecord<'a> {
  pub id: &'a str,
  pub title: &'a str,
  pub content: &'a str,
  pub variables: &'a str,
  pub created_at: &'a str,
  pub updated_at: &'a str,
}

pub struct NewEndpointRecord<'a> {
  pub id: &'a str,
  pub name: &'a str,
  pub provider: &'a str,
  pub base_url: &'a str,
  pub api_key_env: &'a str,
  pub default_model: &'a str,
  pub is_active: bool,
}

pub struct RunRecord<'a> {
  pub id: &'a str,
  pub prompt_id: &'a str,
  pub endpoint_id: &'a str,
  pub model: &'a str,
  pub provider: &'a str,
  pub params: &'a str,
  pub output: &'a str,
  pub latency_ms: i64,
  pub prompt_tokens: u64,
  pub completion_tokens: u64,
  pub ttft_ms: u64,
  pub cost_usd: f64,
  pub redacted_count: usize,
  pub created_at: &'a str,
}

pub struct NewSuiteRecord<'a> {
  pub id: &'a str,
  pub name: &'a str,
  pub description: &'a str,
  pub tags: &'a str,
  pub created_at: &'a str,
}

pub fn endpoint_list(conn: &Connection) -> rusqlite::Result<Vec<Endpoint>> {
  let mut stmt = conn.prepare(
    "SELECT id,name,provider,base_url,api_key_env,default_model,is_active,created_at FROM endpoints ORDER BY created_at DESC",
  )?;
  let rows = stmt.query_map([], map_endpoint)?;
  rows.collect()
}

pub fn suite_list(conn: &Connection) -> rusqlite::Result<Vec<Suite>> {
  let mut stmt = conn.prepare(
    "SELECT s.id,s.name,s.description,s.tags,s.created_at,COUNT(sr.run_id)
     FROM suites s LEFT JOIN suite_runs sr ON sr.suite_id=s.id
     GROUP BY s.id ORDER BY s.created_at DESC",
  )?;
  let rows = stmt.query_map([], map_suite)?;
  rows.collect()
}

pub fn suite_get(conn: &Connection, suite_id: &str) -> rusqlite::Result<Option<Suite>> {
  let mut stmt = conn.prepare(
    "SELECT s.id,s.name,s.description,s.tags,s.created_at,COUNT(sr.run_id)
     FROM suites s LEFT JOIN suite_runs sr ON sr.suite_id=s.id
     WHERE s.id=?1 GROUP BY s.id",
  )?;
  let mut rows = stmt.query(params![suite_id])?;
  match rows.next()? {
    Some(row) => Ok(Some(map_suite(row)?)),
    None => Ok(None),
  }
}

pub fn suite_get_runs(conn: &Connection, suite_id: &str) -> rusqlite::Result<Vec<String>> {
  let mut stmt = conn.prepare("SELECT run_id FROM suite_runs WHERE suite_id=?1 ORDER BY rowid")?;
  let rows = stmt.query_map(params![suite_id], |row| row.get::<_, String>(0))?;
  rows.collect()
}

pub fn fixture_summary(conn: &Connection) -> rusqlite::Result<FixtureSummary> {
  let (prompts, runs, suites): (usize, usize, usize) = conn.query_row(
    "SELECT (SELECT COUNT(*) FROM prompts), (SELECT COUNT(*) FROM runs), (SELECT COUNT(*) FROM suites)",
    [],
    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
  )?;
  Ok(FixtureSummary { prompts, runs, suites })
}

pub fn upsert_prompt(conn: &Connection, input: &NewPromptRecord<'_>) -> rusqlite::Result<String> {
  conn.execute(
    "INSERT INTO prompts (id,title,content,variables,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6)
     ON CONFLICT(id) DO UPDATE SET title=excluded.title, content=excluded.content,
       variables=excluded.variables, updated_at=excluded.updated_at",
    params![
      input.id,
      input.title,
      input.content,
      input.variables,
      input.created_at,
      input.updated_at
    ],
  )?;
  Ok(input.id.to_string())
}

pub fn upsert_endpoint(conn: &Connection, input: &NewEndpointRecord<'_>) -> rusqlite::Result<String> {
  conn.execute(
    "INSERT INTO endpoints (id,name,provider,base_url,api_key_env,default_model,is_active,created_at)
     VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
     ON CONFLICT(id) DO UPDATE SET name=excluded.name, provider=excluded.provider,
       base_url=excluded.base_url, api_key_env=excluded.api_key_env,
       default_model=excluded.default_model, is_active=excluded.is_active",
    params![
      input.id,
      input.name,
      input.provider,
      input.base_url,
      input.api_key_env,
      input.default_model,
      input.is_active as i64,
      Utc::now().to_rfc3339()
    ],
  )?;
  Ok(input.id.to_string())
}

pub fn upsert_run(conn: &Connection, input: &RunRecord<'_>) -> rusqlite::Result<String> {
  conn.execute(
    "INSERT INTO runs (id,prompt_id,endpoint_id,model,params,output,latency_ms,provider,prompt_tokens,completion_tokens,ttft_ms,cost_usd,redacted_count,created_at)
     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
     ON CONFLICT(id) DO UPDATE SET prompt_id=excluded.prompt_id, endpoint_id=excluded.endpoint_id,
       model=excluded.model, params=excluded.params, output=excluded.output,
       latency_ms=excluded.latency_ms, provider=excluded.provider,
       prompt_tokens=excluded.prompt_tokens, completion_tokens=excluded.completion_tokens,
       ttft_ms=excluded.ttft_ms, cost_usd=excluded.cost_usd,
       redacted_count=excluded.redacted_count, created_at=excluded.created_at",
    params![
      input.id,
      input.prompt_id,
      input.endpoint_id,
      input.model,
      input.params,
      input.output,
      input.latency_ms,
      input.provider,
      input.prompt_tokens as i64,
      input.completion_tokens as i64,
      input.ttft_ms as i64,
      input.cost_usd,
      input.redacted_count as i64,
      input.created_at
    ],
  )?;
  Ok(input.id.to_string())
}

pub fn upsert_suite(conn: &Connection, input: &NewSuiteRecord<'_>) -> rusqlite::Result<String> {
  conn.execute(
    "INSERT INTO suites (id,name,description,tags,created_at) VALUES (?1,?2,?3,?4,?5)
     ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description,
       tags=excluded.tags",
    params![
      input.id,
      input.name,
      input.description,
      input.tags,
      input.created_at
    ],
  )?;
  Ok(input.id.to_string())
}

pub fn replace_suite_runs(
  conn: &Connection,
  suite_id: &str,
  run_ids: &[String],
) -> rusqlite::Result<()> {
  conn.execute("DELETE FROM suite_runs WHERE suite_id=?1", params![suite_id])?;
  let mut stmt = conn.prepare("INSERT OR IGNORE INTO suite_runs (suite_id,run_id) VALUES (?1,?2)")?;
  for run_id in run_ids {
    stmt.execute(params![suite_id, run_id])?;
  }
  Ok(())
}

pub fn suite_delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
  conn.execute("DELETE FROM suites WHERE id=?1", params![id])?;
  Ok(())
}

fn map_endpoint(row: &Row<'_>) -> rusqlite::Result<Endpoint> {
  Ok(Endpoint {
    id: row.get(0)?,
    name: row.get(1)?,
    provider: row.get(2)?,
    base_url: row.get(3)?,
    api_key_env: row.get(4)?,
    default_model: row.get(5)?,
    is_active: row.get(6)?,
    created_at: row.get(7)?,
  })
}

fn map_suite(row: &Row<'_>) -> rusqlite::Result<Suite> {
  let tags_raw: String = row.get(3)?;
  Ok(Suite {
    id: row.get(0)?,
    name: row.get(1)?,
    description: row.get(2)?,
    tags: serde_json::from_str(&tags_raw).map_err(|e| rusqlite::Error::InvalidColumnType(3, e.to_string(), rusqlite::types::Type::Text))?,
    created_at: row.get(4)?,
    run_count: row.get(5)?,
  })
}
