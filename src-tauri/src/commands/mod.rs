pub mod fixtures;

use crate::db::{queries, DbPool};
use crate::providers::common::{self, estimate_output_tokens, estimate_cost};
use crate::providers::{
  build_provider, ChatMessage, ProviderKind, RunMetrics, RunParams, RunRequest, StreamChunk,
};
use crate::redaction::redact;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct PingResponse {
  pub message: String,
}

#[tauri::command]
pub fn ping() -> PingResponse {
  PingResponse {
    message: "pong".to_string(),
  }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreatePromptInput {
  pub title: String,
  pub content: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Prompt {
  pub id: String,
  pub title: String,
  pub content: String,
  pub variables: String,
  pub created_at: String,
  pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateRunInput {
  pub prompt_id: String,
  pub endpoint_id: String,
  pub model: String,
  pub params: Option<String>,
  pub output: String,
  pub latency_ms: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Run {
  pub id: String,
  pub prompt_id: String,
  pub endpoint_id: String,
  pub model: String,
  pub params: String,
  pub output: String,
  pub latency_ms: i64,
  pub provider: String,
  pub prompt_tokens: u64,
  pub completion_tokens: u64,
  pub ttft_ms: u64,
  pub cost_usd: f64,
  pub redacted_count: usize,
  pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct ExecuteRunInput {
  pub provider: String,
  pub endpoint: String,
  pub model: String,
  pub params: Option<String>,
  pub messages: Vec<ChatMessage>,
  pub api_key: Option<String>,
  pub api_key_env: Option<String>,
  pub prompt_id: Option<String>,
  pub endpoint_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ExecuteRunResponse {
  pub run_id: String,
}

#[derive(Debug, Clone, Serialize)]
struct ChunkEvent {
  run_id: String,
  text: String,
}

#[derive(Debug, Clone, Serialize)]
struct DoneEvent {
  run_id: String,
  output: String,
  metrics: RunMetrics,
  redacted_count: usize,
  cancelled: bool,
  persisted_run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct ErrorEvent {
  run_id: String,
  message: String,
}

#[derive(Debug, Serialize)]
pub struct RedactionPreview {
  pub text: String,
  pub count: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateEvaluationInput {
  pub run_id: String,
  pub comparison_run_id: Option<String>,
  pub rubric: String,
  pub verdict: Option<String>,
  pub rubric_notes: String,
  pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Evaluation {
  pub id: String,
  pub run_id: String,
  pub comparison_run_id: Option<String>,
  pub rubric: String,
  pub verdict: Option<String>,
  pub rubric_notes: String,
  pub tags: Vec<String>,
  pub created_at: String,
}

#[derive(Default)]
pub struct RunRegistry {
  runs: Mutex<HashMap<String, RunningRun>>,
}

struct RunningRun {
  cancel: CancellationToken,
}

#[tauri::command]
pub async fn prompt_create(
  state: State<'_, Arc<DbPool>>,
  input: CreatePromptInput,
) -> Result<Prompt, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::prompt_create(&conn, &input.title, &input.content).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn prompt_list(state: State<'_, Arc<DbPool>>) -> Result<Vec<Prompt>, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::prompt_list(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn prompt_get(
  state: State<'_, Arc<DbPool>>,
  id: String,
) -> Result<Option<Prompt>, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::prompt_get(&conn, &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn prompt_delete(
  state: State<'_, Arc<DbPool>>,
  id: String,
) -> Result<(), String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::prompt_delete(&conn, &id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_create(
  state: State<'_, Arc<DbPool>>,
  input: CreateRunInput,
) -> Result<Run, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  let params = input.params.unwrap_or_else(|| "{}".to_string());
  queries::run_create(
    &conn,
    &input.prompt_id,
    &input.endpoint_id,
    &input.model,
    &params,
    &input.output,
    input.latency_ms,
  )
  .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn run_list(
  state: State<'_, Arc<DbPool>>,
  prompt_id: Option<String>,
) -> Result<Vec<Run>, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::run_list(&conn, prompt_id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn execute_run(
  app: AppHandle,
  db: State<'_, Arc<DbPool>>,
  registry: State<'_, Arc<RunRegistry>>,
  input: ExecuteRunInput,
) -> Result<ExecuteRunResponse, String> {
  let provider_kind = ProviderKind::parse(&input.provider)?;
  let params: RunParams = match input.params.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
    Some(raw) => serde_json::from_str(raw).map_err(|error| format!("invalid params JSON: {error}"))?,
    None => RunParams::default(),
  };
  let api_key = match (input.api_key, input.api_key_env) {
    (Some(key), _) if !key.is_empty() => Some(key),
    (None, Some(env)) => std::env::var(env).ok().filter(|key| !key.is_empty()),
    _ => None,
  };

  let request = RunRequest {
    endpoint: input.endpoint.clone(),
    model: input.model.clone(),
    messages: input.messages.clone(),
    params,
    api_key,
  };
  let provider_name = provider_kind.as_str().to_string();
  let model = input.model.clone();
  let prompt_chars = common::prompt_chars(&input.messages);
  let params_raw = input.params.unwrap_or_else(|| "{}".to_string());
  let prompt_id = input.prompt_id.clone();
  let endpoint_id = input.endpoint_id.clone();
  let run_id = Uuid::new_v4().to_string();
  let cancel = CancellationToken::new();
  let db = db.inner().clone();
  let registry = registry.inner().clone();

  registry
    .runs
    .lock()
    .map_err(|error| error.to_string())?
    .insert(run_id.clone(), RunningRun { cancel: cancel.clone() });

  let response_run_id = run_id.clone();
  tauri::async_runtime::spawn(async move {
    let provider = match build_provider(&provider_name) {
      Ok(provider) => provider,
      Err(error) => {
        let _ = app.emit(
          "run:error",
          ErrorEvent {
            run_id: run_id.clone(),
            message: error,
          },
        );
        registry.runs.lock().ok().map(|mut runs| runs.remove(&run_id));
        return;
      }
    };

    let mut stream = provider.run_stream(request);
    let started = Instant::now();
    let mut first_token: Option<Instant> = None;
    let mut raw_output = String::new();
    let mut metrics: Option<RunMetrics> = None;
    let mut failed: Option<String> = None;
    let mut cancelled = false;

    loop {
      tokio::select! {
        _ = cancel.cancelled() => {
          cancelled = true;
          break;
        }
        next = stream.next() => {
          match next {
            Some(Ok(StreamChunk::Delta { text })) => {
              if first_token.is_none() {
                first_token = Some(Instant::now());
              }
              raw_output.push_str(&text);
              let (redacted, _) = redact(&text);
              let _ = app.emit(
                "run:chunk",
                ChunkEvent {
                  run_id: run_id.clone(),
                  text: redacted,
                },
              );
            }
            Some(Ok(StreamChunk::Done(found))) => {
              metrics = Some(found);
              break;
            }
            Some(Err(error)) => {
              failed = Some(error);
              break;
            }
            None => break,
          }
        }
      }
    }

    let latency_ms = started.elapsed().as_millis() as u64;
    let (output, redacted_count) = redact(&raw_output);
    let metrics = match metrics {
      Some(found) => {
        let mut found = found;
        found.output_chars = output.chars().count();
        if found.tokens_estimated {
          found.output_tokens = estimate_output_tokens(output.chars().count());
          found.total_tokens = found.prompt_tokens + found.output_tokens;
          found.cost_usd =
            estimate_cost(&found.provider, &found.model, found.prompt_tokens, found.output_tokens);
        }
        found
      }
      None => common::finalize_metrics(
        &provider_name,
        &model,
        prompt_chars,
        output.chars().count(),
        started,
        first_token,
        None,
      ),
    };

    let mut persisted_run_id = None;
    if !cancelled && failed.is_none() {
      let conn = db.0.lock().map_err(|error| error.to_string());
      match conn {
        Ok(conn) => {
          let input = queries::NewRun {
            prompt_id: prompt_id.as_deref(),
            endpoint_id: endpoint_id.as_deref(),
            model: &model,
            provider: &provider_name,
            params: &params_raw,
            output: &output,
            latency_ms: latency_ms as i64,
            prompt_tokens: metrics.prompt_tokens,
            completion_tokens: metrics.output_tokens,
            ttft_ms: metrics.ttft_ms,
            cost_usd: metrics.cost_usd,
            redacted_count,
          };
          match queries::run_create_full(&conn, input) {
            Ok(run) => persisted_run_id = Some(run.id),
            Err(error) => failed = Some(format!("failed to persist run: {error}")),
          }
        }
        Err(error) => failed = Some(format!("database lock failed: {error}")),
      }
    }

    if cancelled || failed.is_none() {
      let event = DoneEvent {
        run_id: run_id.clone(),
        output,
        metrics: metrics.clone(),
        redacted_count,
        cancelled,
        persisted_run_id,
      };
      let _ = app.emit("run:done", event);
    } else if let Some(message) = &failed {
      let _ = app.emit(
        "run:error",
        ErrorEvent {
          run_id: run_id.clone(),
          message: message.clone(),
        },
      );
    }

    registry.runs.lock().ok().map(|mut runs| runs.remove(&run_id));
  });


  Ok(ExecuteRunResponse {
    run_id: response_run_id,
  })
}

#[tauri::command]
pub fn cancel_run(
  registry: State<'_, Arc<RunRegistry>>,
  run_id: String,
) -> Result<bool, String> {
  let entry = registry
    .runs
    .lock()
    .map_err(|error| error.to_string())?
    .remove(&run_id);
  match entry {
    Some(entry) => {
      entry.cancel.cancel();
      Ok(true)
    }
    None => Ok(false),
  }
}

#[tauri::command]
pub fn redact_text(text: String) -> RedactionPreview {
  let (text, count) = redact(&text);
  RedactionPreview { text, count }
}

#[tauri::command]
pub async fn evaluation_create(
  state: State<'_, Arc<DbPool>>,
  input: CreateEvaluationInput,
) -> Result<Evaluation, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  let tags = serde_json::to_string(&input.tags).map_err(|e| e.to_string())?;
  queries::evaluation_create(
    &conn,
    queries::NewEvaluation {
      run_id: &input.run_id,
      comparison_run_id: input.comparison_run_id.as_deref(),
      rubric: &input.rubric,
      verdict: input.verdict.as_deref(),
      rubric_notes: &input.rubric_notes,
      tags: &tags,
    },
  )
  .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn evaluation_list(
  state: State<'_, Arc<DbPool>>,
  run_id: String,
) -> Result<Vec<Evaluation>, String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::evaluation_list(&conn, &run_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn evaluation_delete(
  state: State<'_, Arc<DbPool>>,
  id: String,
) -> Result<(), String> {
  let pool = state.inner();
  let conn = pool.0.lock().map_err(|e| e.to_string())?;
  queries::evaluation_delete(&conn, &id).map_err(|e| e.to_string())
}
