use std::sync::Arc;

use chrono::Utc;
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

use crate::db::{queries, DbPool};
use crate::fixtures::{self, FixtureFormat};

#[tauri::command]
pub async fn export_fixtures(
  format: FixtureFormat,
  redact: bool,
  state: State<'_, Arc<DbPool>>,
) -> Result<String, String> {
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  fixtures::export_content(&conn, format, redact)
}

#[tauri::command]
pub async fn import_fixtures(
  format: FixtureFormat,
  content: String,
  redact: bool,
  state: State<'_, Arc<DbPool>>,
) -> Result<fixtures::ImportResult, String> {
  if content.trim().is_empty() {
    return Err("fixture content is empty".to_string());
  }
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  fixtures::import_content(&conn, format, &content, redact)
}

#[tauri::command]
pub async fn fixture_summary(state: State<'_, Arc<DbPool>>) -> Result<queries::FixtureSummary, String> {
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  queries::fixture_summary(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_suites(state: State<'_, Arc<DbPool>>) -> Result<Vec<queries::Suite>, String> {
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  queries::suite_list(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_suite(
  id: String,
  state: State<'_, Arc<DbPool>>,
) -> Result<(), String> {
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  queries::suite_delete(&conn, &id).map_err(|error| error.to_string())
}

#[derive(Debug, Deserialize)]
pub struct CreateSuiteInput {
  pub name: String,
  pub description: String,
  pub tags: Vec<String>,
  pub run_ids: Vec<String>,
}

#[tauri::command]
pub async fn create_suite(
  input: CreateSuiteInput,
  state: State<'_, Arc<DbPool>>,
) -> Result<queries::Suite, String> {
  let name = input.name.trim();
  if name.is_empty() {
    return Err("suite name is required".to_string());
  }
  if input.run_ids.is_empty() {
    return Err("select at least one run".to_string());
  }
  let conn = state.0.lock().map_err(|error| error.to_string())?;
  let id = Uuid::new_v4().to_string();
  let tags = serde_json::to_string(&input.tags).map_err(|error| error.to_string())?;
  let now = Utc::now().to_rfc3339();
  queries::upsert_suite(
    &conn,
    &queries::NewSuiteRecord {
      id: &id,
      name,
      description: &input.description,
      tags: &tags,
      created_at: &now,
    },
  )
  .map_err(|error| error.to_string())?;
  queries::replace_suite_runs(&conn, &id, &input.run_ids)
    .map_err(|error| error.to_string())?;
  queries::suite_get(&conn, &id)
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "suite not found after creation".to_string())
}
