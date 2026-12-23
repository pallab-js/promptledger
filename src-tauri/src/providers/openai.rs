use super::common;
use super::{Provider, RunMetrics, RunRequest, StreamChunk, Usage};
use async_stream::stream;
use futures_util::StreamExt;
use serde_json::{json, Map, Value};
use std::pin::Pin;
use std::time::Instant;

pub struct OpenAIProvider;

impl Provider for OpenAIProvider {
  fn run_stream(
    &self,
    req: RunRequest,
  ) -> Pin<Box<dyn futures_util::Stream<Item = Result<StreamChunk, String>> + Send>> {
    Box::pin(stream! {
      let started = Instant::now();
      let mut first_token: Option<Instant> = None;
      let mut output_chars = 0usize;
      let mut usage: Option<Usage> = None;
      let mut failed: Option<String> = None;

      let client = match common::client() {
        Ok(client) => client,
        Err(error) => {
          yield Err(error);
          return;
        }
      };

      let body = openai_body(&req);
      let mut request = client.post(common::openai_url(&req.endpoint)).json(&body);
      if let Some(key) = req.api_key.as_deref().filter(|key| !key.is_empty()) {
        request = request.bearer_auth(key);
      }

      let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
          yield Err(format!("openai request failed: {error}"));
          return;
        }
      };
      let response = match common::check_response(response, "openai").await {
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
        if data == "[DONE]" {
          break;
        }
        let value: Value = match serde_json::from_str(&data) {
          Ok(value) => value,
          Err(_) => continue,
        };
        if let Some(error) = value.get("error") {
          failed = Some(error_message(error, "openai"));
          break;
        }
        if let Some(usage_value) = value.get("usage") {
          if let Ok(parsed) = serde_json::from_value::<Usage>(usage_value.clone()) {
            usage = Some(parsed);
          }
        }
        let text = value
          .pointer("/choices/0/delta/content")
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

      if let Some(message) = failed {
        yield Err(message);
        return;
      }

      let metrics: RunMetrics = common::finalize_metrics(
        "openai",
        &req.model,
        common::prompt_chars(&req.messages),
        output_chars,
        started,
        first_token,
        usage,
      );
      yield Ok(StreamChunk::Done(metrics));
    })
  }
}

fn openai_body(req: &RunRequest) -> Value {
  let mut body = Map::new();
  body.insert("model".to_string(), json!(req.model));
  body.insert("messages".to_string(), json!(req.messages));
  body.insert("stream".to_string(), json!(true));
  body.insert(
    "stream_options".to_string(),
    json!({ "include_usage": true }),
  );
  if let Some(value) = req.params.temperature {
    body.insert("temperature".to_string(), json!(value));
  }
  if let Some(value) = req.params.max_tokens {
    body.insert("max_tokens".to_string(), json!(value));
  }
  if let Some(value) = req.params.top_p {
    body.insert("top_p".to_string(), json!(value));
  }
  if let Some(stop) = &req.params.stop {
    body.insert("stop".to_string(), json!(stop));
  }
  for (key, value) in &req.params.extra {
    if matches!(
      key.as_str(),
      "model" | "messages" | "stream" | "stream_options"
    ) {
      continue;
    }
    body.insert(key.clone(), value.clone());
  }
  Value::Object(body)
}

fn error_message(error: &Value, provider: &str) -> String {
  error
    .get("message")
    .and_then(Value::as_str)
    .or_else(|| error.as_str())
    .map(|message| format!("{provider} error: {message}"))
    .unwrap_or_else(|| format!("{provider} error: {error}"))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::providers::{ChatMessage, RunParams};
  use std::io::{Read, Write};

  #[tokio::test]
  async fn streams_openai_sse_and_usage() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("local addr");
    let server = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().expect("accept");
      let mut buffer = [0u8; 1024];
      let _ = stream.read(&mut buffer);
      let body = "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"world\"}}]}\n\n\
                 data: {\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":2}}\n\n\
                 data: [DONE]\n\n";
      let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
      );
      stream.write_all(response.as_bytes()).expect("write");
    });

    let provider = OpenAIProvider;
    let request = RunRequest {
      endpoint: format!("http://{address}"),
      model: "gpt-4o".to_string(),
      messages: vec![ChatMessage {
        role: "user".to_string(),
        content: "hi".to_string(),
      }],
      params: RunParams::default(),
      api_key: None,
    };

    let mut stream = provider.run_stream(request);
    let mut texts = Vec::new();
    let mut metrics = None;
    while let Some(chunk) = stream.next().await {
      match chunk {
        Ok(StreamChunk::Delta { text }) => texts.push(text),
        Ok(StreamChunk::Done(found)) => metrics = Some(found),
        Err(error) => panic!("stream error: {error}"),
      }
    }
    server.join().expect("server");

    assert_eq!(texts.concat(), "Hello world");
    let metrics = metrics.expect("metrics");
    assert_eq!(metrics.prompt_tokens, 10);
    assert_eq!(metrics.output_tokens, 2);
    assert!(!metrics.tokens_estimated);
    assert_eq!(metrics.model, "gpt-4o");
  }
}
