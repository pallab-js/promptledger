use super::common;
use super::{Provider, RunRequest, StreamChunk, Usage};
use async_stream::stream;
use futures_util::StreamExt;
use serde_json::{json, Map, Value};
use std::pin::Pin;
use std::time::Instant;

pub struct OllamaProvider;

impl Provider for OllamaProvider {
  fn run_stream(
    &self,
    req: RunRequest,
  ) -> Pin<Box<dyn futures_util::Stream<Item = Result<StreamChunk, String>> + Send>> {
    Box::pin(stream! {
      let started = Instant::now();
      let mut first_token: Option<Instant> = None;
      let mut output_chars = 0usize;
      let mut usage = Usage::default();
      let mut failed: Option<String> = None;

      let client = match common::client() {
        Ok(client) => client,
        Err(error) => {
          yield Err(error);
          return;
        }
      };

      let generate = req
        .params
        .extra
        .get("generate")
        .and_then(Value::as_bool)
        .unwrap_or(false);
      let body = ollama_body(&req, generate);
      let request = client.post(common::ollama_url(&req.endpoint, generate)).json(&body);

      let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
          yield Err(format!("ollama request failed: {error}"));
          return;
        }
      };
      let response = match common::check_response(response, "ollama").await {
        Ok(response) => response,
        Err(error) => {
          yield Err(error);
          return;
        }
      };

      let mut buffer = String::new();
      let mut lines = response.bytes_stream();
      'stream: while let Some(chunk) = lines.next().await {
        let chunk = match chunk {
          Ok(chunk) => chunk,
          Err(error) => {
            failed = Some(format!("ollama stream read error: {error}"));
            break;
          }
        };
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(index) = buffer.find('\n') {
          let line = buffer[..index].trim_end_matches('\r').to_string();
          buffer.drain(..=index);
          let line = line.trim();
          if line.is_empty() {
            continue;
          }
          let value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(_) => continue,
          };
          if value.get("error").is_some() {
            failed = Some(error_message(&value, "ollama"));
            break 'stream;
          }
          let text = value
            .pointer("/message/content")
            .or_else(|| value.get("response"))
            .and_then(Value::as_str)
            .unwrap_or("");
          if !text.is_empty() {
            if first_token.is_none() {
              first_token = Some(Instant::now());
            }
            output_chars += text.chars().count();
            yield Ok(StreamChunk::Delta {
              text: text.to_string(),
            });
          }
          if value.get("done").and_then(Value::as_bool).unwrap_or(false) {
            usage.prompt_tokens = value
              .get("prompt_eval_count")
              .and_then(Value::as_u64);
            usage.completion_tokens = value.get("eval_count").and_then(Value::as_u64);
            break 'stream;
          }
        }
      }

      if let Some(message) = failed {
        yield Err(message);
        return;
      }

      let metrics = common::finalize_metrics(
        "ollama",
        &req.model,
        common::prompt_chars(&req.messages),
        output_chars,
        started,
        first_token,
        Some(usage),
      );
      yield Ok(StreamChunk::Done(metrics));
    })
  }
}

fn ollama_body(req: &RunRequest, generate: bool) -> Value {
  let mut body = Map::new();
  body.insert("model".to_string(), json!(req.model));
  body.insert("stream".to_string(), json!(true));
  if generate {
    let prompt = req
      .messages
      .iter()
      .rev()
      .find(|message| message.role == "user")
      .or_else(|| req.messages.last())
      .map(|message| message.content.clone())
      .unwrap_or_default();
    body.insert("prompt".to_string(), json!(prompt));
  } else {
    body.insert("messages".to_string(), json!(req.messages));
  }

  let mut options = Map::new();
  if let Some(value) = req.params.temperature {
    options.insert("temperature".to_string(), json!(value));
  }
  if let Some(value) = req.params.max_tokens {
    options.insert("num_predict".to_string(), json!(value));
  }
  if let Some(value) = req.params.top_p {
    options.insert("top_p".to_string(), json!(value));
  }
  if let Some(stop) = &req.params.stop {
    options.insert("stop".to_string(), json!(stop));
  }
  body.insert("options".to_string(), Value::Object(options));

  for (key, value) in &req.params.extra {
    if matches!(
      key.as_str(),
      "generate" | "model" | "messages" | "prompt" | "stream" | "options"
    ) {
      continue;
    }
    body.insert(key.clone(), value.clone());
  }
  Value::Object(body)
}

fn error_message(value: &Value, provider: &str) -> String {
  value
    .get("error")
    .and_then(Value::as_str)
    .map(|message| format!("{provider} error: {message}"))
    .unwrap_or_else(|| format!("{provider} error: {value}"))
}
