use super::common;
use super::{Provider, RunRequest, StreamChunk, Usage};
use async_stream::stream;
use futures_util::StreamExt;
use serde_json::{json, Map, Value};
use std::pin::Pin;
use std::time::Instant;

pub struct AnthropicProvider;

impl Provider for AnthropicProvider {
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

      let body = anthropic_body(&req);
      let mut request = client
        .post(common::anthropic_url(&req.endpoint))
        .json(&body)
        .header("anthropic-version", "2023-06-01");
      if let Some(key) = req.api_key.as_deref().filter(|key| !key.is_empty()) {
        request = request.header("x-api-key", key);
      }

      let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
          yield Err(format!("anthropic request failed: {error}"));
          return;
        }
      };
      let response = match common::check_response(response, "anthropic").await {
        Ok(response) => response,
        Err(error) => {
          yield Err(error);
          return;
        }
      };

      let mut lines = common::sse_data_stream(response);
      while let Some(item) = lines.next().await {
        let data = match item {
          Ok(data) => data,
          Err(error) => {
            failed = Some(error);
            break;
          }
        };
        let value: Value = match serde_json::from_str(&data) {
          Ok(value) => value,
          Err(_) => continue,
        };
        let event_type = value
          .get("type")
          .and_then(Value::as_str)
          .unwrap_or("");

        match event_type {
          "message_start" => {
            if let Some(input_tokens) = value
              .pointer("/message/usage/input_tokens")
              .and_then(Value::as_u64)
            {
              usage.prompt_tokens = Some(input_tokens);
            }
          }
          "content_block_delta" => {
            let text = value
              .pointer("/delta/text")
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
          }
          "message_delta" => {
            if let Some(output_tokens) = value
              .pointer("/usage/output_tokens")
              .and_then(Value::as_u64)
            {
              usage.completion_tokens = Some(output_tokens);
            }
          }
          "error" => {
            failed = Some(error_message(&value, "anthropic"));
            break;
          }
          _ => {}
        }
      }

      if let Some(message) = failed {
        yield Err(message);
        return;
      }

      let metrics = common::finalize_metrics(
        "anthropic",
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

fn anthropic_body(req: &RunRequest) -> Value {
  let mut body = Map::new();
  body.insert("model".to_string(), json!(req.model));
  if let Some(value) = req.params.max_tokens {
    body.insert("max_tokens".to_string(), json!(value));
  }
  body.insert("messages".to_string(), json!(req.messages));
  body.insert("stream".to_string(), json!(true));
  if let Some(value) = req.params.temperature {
    body.insert("temperature".to_string(), json!(value));
  }
  if let Some(value) = req.params.top_p {
    body.insert("top_p".to_string(), json!(value));
  }
  if let Some(stop) = &req.params.stop {
    body.insert("stop_sequences".to_string(), json!(stop));
  }
  for (key, value) in &req.params.extra {
    if matches!(
      key.as_str(),
      "model" | "messages" | "stream" | "max_tokens" | "temperature" | "top_p" | "stop_sequences"
    ) {
      continue;
    }
    body.insert(key.clone(), value.clone());
  }
  Value::Object(body)
}

fn error_message(value: &Value, provider: &str) -> String {
  value
    .pointer("/error/message")
    .and_then(Value::as_str)
    .or_else(|| value.get("message").and_then(Value::as_str))
    .map(|message| format!("{provider} error: {message}"))
    .unwrap_or_else(|| format!("{provider} error: {value}"))
}
