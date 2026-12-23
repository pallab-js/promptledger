use std::collections::HashMap;

use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::queries;
use crate::redaction::redact;

pub const FIXTURE_KIND: &str = "promptledger-fixtures";
pub const FIXTURE_VERSION: u32 = 1;
const STANDALONE_PROMPT: &str = "__promptless__";
const STANDALONE_ENDPOINT: &str = "__endpointless__";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FixtureFormat {
  Json,
  Jsonl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureBundle {
  #[serde(default = "default_version")]
  pub version: u32,
  #[serde(default = "default_kind")]
  pub kind: String,
  #[serde(default)]
  pub exported_at: String,
  #[serde(default)]
  pub endpoints: Vec<FixtureEndpoint>,
  #[serde(default)]
  pub prompts: Vec<FixturePrompt>,
  #[serde(default)]
  pub runs: Vec<FixtureRun>,
  #[serde(default)]
  pub suites: Vec<FixtureSuite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureEndpoint {
  pub id: String,
  pub name: String,
  pub provider: String,
  pub base_url: String,
  pub api_key_env: String,
  pub default_model: String,
  #[serde(default = "default_true")]
  pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixturePrompt {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub id: Option<String>,
  pub title: String,
  pub content: String,
  #[serde(default)]
  pub variables: Vec<String>,
  #[serde(default)]
  pub created_at: String,
  #[serde(default)]
  pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureRun {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub id: Option<String>,
  pub prompt_id: String,
  pub endpoint_id: String,
  pub model: String,
  #[serde(default)]
  pub params: String,
  #[serde(default)]
  pub output: String,
  #[serde(default)]
  pub latency_ms: i64,
  pub provider: String,
  #[serde(default)]
  pub prompt_tokens: u64,
  #[serde(default)]
  pub completion_tokens: u64,
  #[serde(default)]
  pub ttft_ms: u64,
  #[serde(default)]
  pub cost_usd: f64,
  #[serde(default)]
  pub redacted_count: usize,
  #[serde(default)]
  pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixtureSuite {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub id: Option<String>,
  pub name: String,
  #[serde(default)]
  pub description: String,
  #[serde(default)]
  pub tags: Vec<String>,
  #[serde(default)]
  pub run_ids: Vec<String>,
  #[serde(default)]
  pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum FixtureRecord {
  Endpoint(FixtureEndpoint),
  Prompt(FixturePrompt),
  Run(FixtureRun),
  Suite(FixtureSuite),
}

#[derive(Debug, Default)]
pub struct FixtureRecords {
  pub endpoints: Vec<FixtureEndpoint>,
  pub prompts: Vec<FixturePrompt>,
  pub runs: Vec<FixtureRun>,
  pub suites: Vec<FixtureSuite>,
}

#[derive(Debug, Serialize)]
pub struct ImportResult {
  pub endpoints_imported: usize,
  pub prompts_imported: usize,
  pub runs_imported: usize,
  pub suites_imported: usize,
  pub skipped: usize,
  pub redacted: bool,
}

fn default_version() -> u32 {
  FIXTURE_VERSION
}

fn default_kind() -> String {
  FIXTURE_KIND.to_string()
}

fn default_true() -> bool {
  true
}

fn parse_variables(raw: &str) -> Vec<String> {
  serde_json::from_str(raw).unwrap_or_default()
}

fn parse(content: &str, format: FixtureFormat) -> Result<FixtureRecords, String> {
  match format {
    FixtureFormat::Json => {
      let bundle: FixtureBundle =
        serde_json::from_str(content).map_err(|error| format!("invalid fixture JSON: {error}"))?;
      if bundle.version != FIXTURE_VERSION {
        return Err(format!(
          "unsupported fixture version {} (expected {FIXTURE_VERSION})",
          bundle.version
        ));
      }
      if bundle.kind != FIXTURE_KIND {
        return Err("fixture is not a PromptLedger fixture bundle".to_string());
      }
      Ok(FixtureRecords {
        endpoints: bundle.endpoints,
        prompts: bundle.prompts,
        runs: bundle.runs,
        suites: bundle.suites,
      })
    }
    FixtureFormat::Jsonl => {
      let mut aggregated = FixtureRecords::default();
      for (index, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
          continue;
        }
        let record: FixtureRecord = serde_json::from_str(line)
          .map_err(|error| format!("invalid fixture JSONL on line {}: {error}", index + 1))?;
        match record {
          FixtureRecord::Endpoint(endpoint) => aggregated.endpoints.push(endpoint),
          FixtureRecord::Prompt(prompt) => aggregated.prompts.push(prompt),
          FixtureRecord::Run(run) => aggregated.runs.push(run),
          FixtureRecord::Suite(suite) => aggregated.suites.push(suite),
        }
      }
      if aggregated.endpoints.is_empty()
        && aggregated.prompts.is_empty()
        && aggregated.runs.is_empty()
        && aggregated.suites.is_empty()
      {
        return Err("fixture contains no records".to_string());
      }
      Ok(aggregated)
    }
  }
}

fn export_bundle(conn: &Connection, redact_secrets: bool) -> Result<FixtureBundle, String> {
  let prompts = queries::prompt_list(conn)
    .map_err(|error| error.to_string())?
    .into_iter()
    .map(|prompt| {
      let (content, _) = if redact_secrets {
        redact(&prompt.content)
      } else {
        (prompt.content.clone(), 0)
      };
      FixturePrompt {
        id: Some(prompt.id),
        title: prompt.title,
        content,
        variables: parse_variables(&prompt.variables),
        created_at: prompt.created_at,
        updated_at: prompt.updated_at,
      }
    })
    .collect();
  let runs = queries::run_list(conn, None)
    .map_err(|error| error.to_string())?
    .into_iter()
    .map(|run| {
      let (params, _) = if redact_secrets {
        redact(&run.params)
      } else {
        (run.params.clone(), 0)
      };
      let (output, _) = if redact_secrets {
        redact(&run.output)
      } else {
        (run.output.clone(), 0)
      };
      FixtureRun {
        id: Some(run.id),
        prompt_id: run.prompt_id,
        endpoint_id: run.endpoint_id,
        model: run.model,
        params,
        output,
        latency_ms: run.latency_ms,
        provider: run.provider,
        prompt_tokens: run.prompt_tokens,
        completion_tokens: run.completion_tokens,
        ttft_ms: run.ttft_ms,
        cost_usd: run.cost_usd,
        redacted_count: run.redacted_count,
        created_at: run.created_at,
      }
    })
    .collect();
  let mut suites = Vec::new();
  for suite in queries::suite_list(conn).map_err(|error| error.to_string())? {
    let run_ids = queries::suite_get_runs(conn, &suite.id).map_err(|error| error.to_string())?;
    let (description, _) = if redact_secrets {
      redact(&suite.description)
    } else {
      (suite.description.clone(), 0)
    };
    suites.push(FixtureSuite {
      id: Some(suite.id),
      name: suite.name,
      description,
      tags: suite.tags,
      run_ids,
      created_at: suite.created_at,
    });
  }
  let endpoints = queries::endpoint_list(conn)
    .map_err(|error| error.to_string())?
    .into_iter()
    .map(|endpoint| FixtureEndpoint {
      id: endpoint.id,
      name: endpoint.name,
      provider: endpoint.provider,
      base_url: endpoint.base_url,
      api_key_env: endpoint.api_key_env,
      default_model: endpoint.default_model,
      is_active: endpoint.is_active,
    })
    .collect();

  Ok(FixtureBundle {
    version: FIXTURE_VERSION,
    kind: FIXTURE_KIND.to_string(),
    exported_at: Utc::now().to_rfc3339(),
    endpoints,
    prompts,
    runs,
    suites,
  })
}

fn to_jsonl(bundle: &FixtureBundle) -> Result<String, String> {
  let mut lines = Vec::new();
  for endpoint in &bundle.endpoints {
    lines.push(
      serde_json::to_string(&FixtureRecord::Endpoint(endpoint.clone()))
        .map_err(|error| error.to_string())?,
    );
  }
  for prompt in &bundle.prompts {
    lines.push(
      serde_json::to_string(&FixtureRecord::Prompt(prompt.clone()))
        .map_err(|error| error.to_string())?,
    );
  }
  for run in &bundle.runs {
    lines.push(
      serde_json::to_string(&FixtureRecord::Run(run.clone())).map_err(|error| error.to_string())?,
    );
  }
  for suite in &bundle.suites {
    lines.push(
      serde_json::to_string(&FixtureRecord::Suite(suite.clone())).map_err(|error| error.to_string())?,
    );
  }
  if lines.is_empty() {
    return Ok(String::new());
  }
  Ok(format!("{}\n", lines.join("\n")))
}

pub fn export_content(conn: &Connection, format: FixtureFormat, redact_secrets: bool) -> Result<String, String> {
  let bundle = export_bundle(conn, redact_secrets)?;
  match format {
    FixtureFormat::Json => serde_json::to_string_pretty(&bundle)
      .map_err(|error| format!("failed to encode fixtures: {error}")),
    FixtureFormat::Jsonl => to_jsonl(&bundle),
  }
}

fn row_exists(conn: &Connection, sql: &str, value: &str) -> Result<bool, String> {
  match conn.query_row(sql, params![value], |row| row.get::<_, i64>(0)) {
    Ok(_) => Ok(true),
    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
    Err(error) => Err(error.to_string()),
  }
}

fn ensure_prompt(
  conn: &Connection,
  id: &str,
  title: &str,
  content: &str,
  now: &str,
) -> rusqlite::Result<()> {
  queries::upsert_prompt(
    conn,
    &queries::NewPromptRecord {
      id,
      title,
      content,
      variables: "[]",
      created_at: now,
      updated_at: now,
    },
  )?;
  Ok(())
}

fn ensure_endpoint(
  conn: &Connection,
  id: &str,
  provider: &str,
  default_model: &str,
) -> rusqlite::Result<()> {
  queries::upsert_endpoint(
    conn,
    &queries::NewEndpointRecord {
      id,
      name: id,
      provider,
      base_url: "",
      api_key_env: "",
      default_model,
      is_active: false,
    },
  )?;
  Ok(())
}

pub fn import_content(
  conn: &Connection,
  format: FixtureFormat,
  content: &str,
  redact_secrets: bool,
) -> Result<ImportResult, String> {
  let records = parse(content, format)?;
  import_records(conn, records, redact_secrets)
}

fn import_records(
  conn: &Connection,
  records: FixtureRecords,
  redact_secrets: bool,
) -> Result<ImportResult, String> {
  let tx = conn
    .unchecked_transaction()
    .map_err(|error| format!("failed to start fixture import: {error}"))?;
  tx.execute_batch("PRAGMA defer_foreign_keys = ON")
    .map_err(|error| format!("failed to prepare fixture import: {error}"))?;

  let mut result = ImportResult {
    endpoints_imported: 0,
    prompts_imported: 0,
    runs_imported: 0,
    suites_imported: 0,
    skipped: 0,
    redacted: redact_secrets,
  };
  let now = Utc::now().to_rfc3339();

  for endpoint in &records.endpoints {
    queries::upsert_endpoint(
      &tx,
      &queries::NewEndpointRecord {
        id: &endpoint.id,
        name: &endpoint.name,
        provider: &endpoint.provider,
        base_url: &endpoint.base_url,
        api_key_env: &endpoint.api_key_env,
        default_model: &endpoint.default_model,
        is_active: endpoint.is_active,
      },
    )
    .map_err(|error| format!("failed to import endpoint: {error}"))?;
    result.endpoints_imported += 1;
  }

  let mut prompt_map: HashMap<String, String> = HashMap::new();
  for (index, prompt) in records.prompts.iter().enumerate() {
    let explicit = prompt.id.clone().filter(|id| !id.trim().is_empty());
    let old_key = explicit.clone().unwrap_or_else(|| format!("__prompt_{index}"));
    let id = explicit.unwrap_or_else(|| Uuid::new_v4().to_string());
    let content = if redact_secrets {
      redact(&prompt.content).0
    } else {
      prompt.content.clone()
    };
    let variables = serde_json::to_string(&prompt.variables)
      .map_err(|error| format!("failed to encode prompt variables: {error}"))?;
    let created_at = if prompt.created_at.is_empty() {
      now.clone()
    } else {
      prompt.created_at.clone()
    };
    let updated_at = if prompt.updated_at.is_empty() {
      created_at.clone()
    } else {
      prompt.updated_at.clone()
    };
    queries::upsert_prompt(
      &tx,
      &queries::NewPromptRecord {
        id: &id,
        title: &prompt.title,
        content: &content,
        variables: &variables,
        created_at: &created_at,
        updated_at: &updated_at,
      },
    )
    .map_err(|error| format!("failed to import prompt: {error}"))?;
    prompt_map.insert(old_key, id);
    result.prompts_imported += 1;
  }

  let mut run_map: HashMap<String, String> = HashMap::new();
  for (index, run) in records.runs.iter().enumerate() {
    let explicit = run.id.clone().filter(|id| !id.trim().is_empty());
    let old_key = explicit.clone().unwrap_or_else(|| format!("__run_{index}"));
    let id = explicit.unwrap_or_else(|| Uuid::new_v4().to_string());

    let prompt_id = if run.prompt_id.trim().is_empty() {
      if !row_exists(&tx, "SELECT 1 FROM prompts WHERE id=?1", STANDALONE_PROMPT)? {
        ensure_prompt(&tx, STANDALONE_PROMPT, "Standalone run", "", &now)
          .map_err(|error| format!("failed to import standalone run: {error}"))?;
      }
      STANDALONE_PROMPT.to_string()
    } else if let Some(prompt_id) = prompt_map.get(&run.prompt_id) {
      prompt_id.clone()
    } else {
      result.skipped += 1;
      continue;
    };

    let endpoint_id = if run.endpoint_id.trim().is_empty() {
      if !row_exists(&tx, "SELECT 1 FROM endpoints WHERE id=?1", STANDALONE_ENDPOINT)? {
        ensure_endpoint(&tx, STANDALONE_ENDPOINT, &run.provider, &run.model)
          .map_err(|error| format!("failed to import standalone run: {error}"))?;
      }
      STANDALONE_ENDPOINT.to_string()
    } else if row_exists(&tx, "SELECT 1 FROM endpoints WHERE id=?1", &run.endpoint_id)? {
      run.endpoint_id.clone()
    } else {
      let stub_id = Uuid::new_v4().to_string();
      ensure_endpoint(&tx, &stub_id, &run.provider, &run.model)
        .map_err(|error| format!("failed to import run endpoint: {error}"))?;
      stub_id
    };

    let params = if redact_secrets { redact(&run.params).0 } else { run.params.clone() };
    let output = if redact_secrets { redact(&run.output).0 } else { run.output.clone() };
    let created_at = if run.created_at.is_empty() {
      now.clone()
    } else {
      run.created_at.clone()
    };
    queries::upsert_run(
      &tx,
      &queries::RunRecord {
        id: &id,
        prompt_id: &prompt_id,
        endpoint_id: &endpoint_id,
        model: &run.model,
        provider: &run.provider,
        params: &params,
        output: &output,
        latency_ms: run.latency_ms,
        prompt_tokens: run.prompt_tokens,
        completion_tokens: run.completion_tokens,
        ttft_ms: run.ttft_ms,
        cost_usd: run.cost_usd,
        redacted_count: run.redacted_count,
        created_at: &created_at,
      },
    )
    .map_err(|error| format!("failed to import run: {error}"))?;
    run_map.insert(old_key, id);
    result.runs_imported += 1;
  }

  for suite in &records.suites {
    let explicit = suite.id.clone().filter(|id| !id.trim().is_empty());
    let id = explicit.unwrap_or_else(|| Uuid::new_v4().to_string());
    let run_ids: Vec<String> = suite
      .run_ids
      .iter()
      .filter_map(|run_id| run_map.get(run_id).cloned())
      .collect();
    if run_ids.len() != suite.run_ids.len() {
      result.skipped += suite.run_ids.len() - run_ids.len();
    }
    let tags = serde_json::to_string(&suite.tags)
      .map_err(|error| format!("failed to encode suite tags: {error}"))?;
    let created_at = if suite.created_at.is_empty() {
      now.clone()
    } else {
      suite.created_at.clone()
    };
    queries::upsert_suite(
      &tx,
      &queries::NewSuiteRecord {
        id: &id,
        name: &suite.name,
        description: &suite.description,
        tags: &tags,
        created_at: &created_at,
      },
    )
    .map_err(|error| format!("failed to import suite: {error}"))?;
    queries::replace_suite_runs(&tx, &id, &run_ids)
      .map_err(|error| format!("failed to import suite runs: {error}"))?;
    result.suites_imported += 1;
  }

  tx.commit()
    .map_err(|error| format!("failed to commit fixture import: {error}"))?;
  Ok(result)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::db::migrations;

  fn memory_db() -> Connection {
    let conn = Connection::open_in_memory().expect("open in-memory database");
    migrations::run(&conn).expect("run migrations");
    conn
  }

  fn fixture_data(conn: &Connection) -> (String, String, String, String) {
    let endpoint_id = "endpoint-1";
    let prompt_id = "prompt-1";
    let run_id = "run-1";
    let suite_id = "suite-1";
    let now = "2026-01-01T00:00:00.000Z";

    queries::upsert_endpoint(
      conn,
      &queries::NewEndpointRecord {
        id: endpoint_id,
        name: "Test endpoint",
        provider: "openai",
        base_url: "https://api.example.com/v1",
        api_key_env: "TEST_API_KEY",
        default_model: "gpt-4o",
        is_active: true,
      },
    )
    .expect("insert endpoint");

    queries::upsert_prompt(
      conn,
      &queries::NewPromptRecord {
        id: prompt_id,
        title: "Prompt",
        content: "Hello {{name}}",
        variables: "[\"name\"]",
        created_at: now,
        updated_at: now,
      },
    )
    .expect("insert prompt");

    queries::upsert_run(
      conn,
      &queries::RunRecord {
        id: run_id,
        prompt_id,
        endpoint_id,
        model: "gpt-4o",
        provider: "openai",
        params: "{\"temperature\":0}",
        output: "Hello world",
        latency_ms: 42,
        prompt_tokens: 5,
        completion_tokens: 2,
        ttft_ms: 10,
        cost_usd: 0.001,
        redacted_count: 0,
        created_at: now,
      },
    )
    .expect("insert run");

    queries::upsert_suite(
      conn,
      &queries::NewSuiteRecord {
        id: suite_id,
        name: "Regression",
        description: "Core suite",
        tags: "[\"nightly\"]",
        created_at: now,
      },
    )
    .expect("insert suite");
    queries::replace_suite_runs(conn, suite_id, &[run_id.to_string()]).expect("link suite");

    (endpoint_id.to_string(), prompt_id.to_string(), run_id.to_string(), suite_id.to_string())
  }

  #[test]
  fn exports_json_bundle_and_round_trips() {
    let source = memory_db();
    let (endpoint_id, prompt_id, run_id, suite_id) = fixture_data(&source);

    let json = export_content(&source, FixtureFormat::Json, false).expect("export json");
    let bundle: FixtureBundle =
      serde_json::from_str(&json).expect("parse exported bundle");
    assert_eq!(bundle.kind, FIXTURE_KIND);
    assert_eq!(bundle.version, FIXTURE_VERSION);
    assert_eq!(bundle.endpoints.len(), 1);
    assert_eq!(bundle.prompts.len(), 1);
    assert_eq!(bundle.runs.len(), 1);
    assert_eq!(bundle.suites.len(), 1);
    assert_eq!(bundle.prompts[0].id.as_deref(), Some(prompt_id.as_str()));
    assert_eq!(bundle.runs[0].id.as_deref(), Some(run_id.as_str()));
    assert_eq!(bundle.suites[0].run_ids, vec![run_id.clone()]);
    assert_eq!(bundle.endpoints[0].id, endpoint_id);

    let target = memory_db();
    let result = import_content(&target, FixtureFormat::Json, &json, false).expect("import json");
    assert_eq!(result.prompts_imported, 1);
    assert_eq!(result.runs_imported, 1);
    assert_eq!(result.suites_imported, 1);
    assert_eq!(result.skipped, 0);

    let runs = queries::run_list(&target, None).expect("list runs");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].output, "Hello world");
    let suites = queries::suite_list(&target).expect("list suites");
    assert_eq!(suites.len(), 1);
    assert_eq!(suites[0].run_count, 1);
    assert_eq!(queries::suite_get_runs(&target, &suite_id).expect("suite runs"), vec![run_id]);
  }

  #[test]
  fn redacts_export_and_import() {
    let source = memory_db();
    fixture_data(&source);
    let secret = "sk-abcdefghijklmnopqrstuvwxyz123456";
    {
      let mut stmt = source
        .prepare("UPDATE runs SET output=?1 WHERE id=?2")
        .expect("prepare update");
      stmt.execute(params![format!("token {secret} here"), "run-1"])
        .expect("redact fixture output");
    }

    let redacted = export_content(&source, FixtureFormat::Json, true).expect("export redacted");
    assert!(!redacted.contains(secret));
    assert!(redacted.contains("[REDACTED:OPENAI_KEY]"));

    let plain = export_content(&source, FixtureFormat::Json, false).expect("export plain");
    assert!(plain.contains(secret));

    let target = memory_db();
    let result = import_content(&target, FixtureFormat::Json, &redacted, true).expect("import redacted");
    assert!(result.redacted);
    let runs = queries::run_list(&target, None).expect("list runs");
    assert!(!runs[0].output.contains(secret));
    assert!(runs[0].output.contains("[REDACTED:OPENAI_KEY]"));
  }

  #[test]
  fn imports_jsonl_records() {
    let source = memory_db();
    let (_, _, _, suite_id) = fixture_data(&source);
    let jsonl = export_content(&source, FixtureFormat::Jsonl, false).expect("export jsonl");
    assert!(jsonl.lines().all(|line| !line.trim().is_empty()));

    let target = memory_db();
    let result = import_content(&target, FixtureFormat::Jsonl, &jsonl, false).expect("import jsonl");
    assert_eq!(result.prompts_imported, 1);
    assert_eq!(result.runs_imported, 1);
    assert_eq!(result.suites_imported, 1);
    assert_eq!(result.endpoints_imported, 1);
    assert_eq!(result.skipped, 0);
    assert_eq!(queries::suite_list(&target).expect("suites")[0].id, suite_id);
  }

  #[test]
  fn jsonl_import_redacts_text() {
    let record = serde_json::json!({
      "type": "prompt",
      "title": "Secret prompt",
      "content": "mail jane.doe@example.com",
      "variables": [],
      "created_at": "2026-01-01T00:00:00.000Z",
      "updated_at": "2026-01-01T00:00:00.000Z"
    });
    let target = memory_db();
    let result = import_content(
      &target,
      FixtureFormat::Jsonl,
      &format!("{record}\n"),
      true,
    )
    .expect("import jsonl redacted");
    assert_eq!(result.prompts_imported, 1);
    let prompts = queries::prompt_list(&target).expect("list prompts");
    assert!(!prompts[0].content.contains("jane.doe@example.com"));
    assert!(prompts[0].content.contains("[REDACTED:EMAIL]"));
  }

  #[test]
  fn rejects_unknown_version() {
    let target = memory_db();
    let error = import_content(
      &target,
      FixtureFormat::Json,
      "{\"version\":99,\"kind\":\"promptledger-fixtures\"}",
      false,
    )
    .expect_err("reject version");
    assert!(error.contains("unsupported fixture version"));
  }
}
