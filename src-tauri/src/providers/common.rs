use futures_util::StreamExt;
use reqwest::Client;
use std::pin::Pin;
use std::time::Instant;

use super::{RunMetrics, Usage};

pub fn client() -> Result<Client, String> {
  Client::builder()
    .connect_timeout(std::time::Duration::from_secs(10))
    .timeout(std::time::Duration::from_secs(120))
    .build()
    .map_err(|e| format!("failed to build HTTP client: {e}"))
}

pub fn openai_url(endpoint: &str) -> String {
  let base = endpoint.trim().trim_end_matches('/');
  if base.contains("/chat/completions") {
    return base.to_string();
  }
  let base = if base.ends_with("/v1") {
    base.to_string()
  } else {
    format!("{base}/v1")
  };
  format!("{base}/chat/completions")
}

pub fn anthropic_url(endpoint: &str) -> String {
  let base = endpoint.trim().trim_end_matches('/');
  if base.contains("/messages") {
    return base.to_string();
  }
  let base = if base.ends_with("/v1") {
    base.to_string()
  } else {
    format!("{base}/v1")
  };
  format!("{base}/messages")
}

pub fn ollama_url(endpoint: &str, generate: bool) -> String {
  let base = endpoint.trim().trim_end_matches('/');
  let path = if generate { "/api/generate" } else { "/api/chat" };
  if base.ends_with(path) {
    return base.to_string();
  }
  format!("{base}{path}")
}

pub async fn check_response(
  response: reqwest::Response,
  provider: &str,
) -> Result<reqwest::Response, String> {
  if response.status().is_success() {
    return Ok(response);
  }
  let status = response.status();
  let body = response.text().await.unwrap_or_default();
  Err(format!("{provider} request failed ({status}): {body}"))
}

pub fn sse_data_stream(
  response: reqwest::Response,
) -> Pin<Box<dyn futures_util::Stream<Item = Result<String, String>> + Send>> {
  Box::pin(async_stream::stream! {
    let mut buffer = String::new();
    let mut response = response.bytes_stream();
    while let Some(chunk) = response.next().await {
      let chunk = chunk.map_err(|e| format!("stream read error: {e}"))?;
      buffer.push_str(&String::from_utf8_lossy(&chunk));
      while let Some(index) = buffer.find('\n') {
        let line = buffer[..index].trim_end_matches('\r').to_string();
        buffer.drain(..=index);
        let line = line.trim();
        if line.is_empty() || line.starts_with(':') {
          continue;
        }
        if let Some(data) = line.strip_prefix("data:") {
          let data = data.trim();
          if !data.is_empty() {
            yield Ok(data.to_string());
          }
        }
      }
    }
    let trailing = buffer.trim();
    if let Some(data) = trailing.strip_prefix("data:") {
      let data = data.trim();
      if !data.is_empty() {
        yield Ok(data.to_string());
      }
    }
  })
}

pub fn estimate_prompt_tokens(chars: usize) -> u64 {
  ((chars as f64 / 4.0).ceil() as u64) + 4
}

pub fn estimate_output_tokens(chars: usize) -> u64 {
  if chars == 0 {
    0
  } else {
    ((chars as f64 / 4.0).ceil() as u64).max(1)
  }
}

fn pricing(model: &str) -> Option<(f64, f64)> {
  let model = model.to_lowercase();
  let pair = if model.contains("gpt-4o-mini") {
    (0.15, 0.60)
  } else if model.contains("gpt-4o") {
    (2.50, 10.00)
  } else if model.contains("gpt-4.1-nano") {
    (0.10, 0.40)
  } else if model.contains("gpt-4.1-mini") {
    (0.40, 1.60)
  } else if model.contains("gpt-4.1") {
    (2.00, 8.00)
  } else if model.contains("o3-mini") || model.contains("o1-mini") {
    (1.10, 4.40)
  } else if model.contains("o1") || model.contains("o3") {
    (15.00, 60.00)
  } else if model.contains("gpt-4-turbo") || model.contains("gpt-4") {
    (30.00, 60.00)
  } else if model.contains("gpt-3.5") {
    (0.50, 1.50)
  } else if model.contains("claude-haiku-4-5") {
    (1.00, 5.00)
  } else if model.contains("claude-3-5-haiku") {
    (0.80, 4.00)
  } else if model.contains("claude-opus-4") || model.contains("claude-3-opus") {
    if model.contains("claude-3-opus") {
      (15.00, 75.00)
    } else {
      (5.00, 25.00)
    }
  } else if model.contains("claude-sonnet") || model.contains("claude-3-7-sonnet") || model.contains("claude-3-5-sonnet") {
    (3.00, 15.00)
  } else {
    return None;
  };
  Some(pair)
}

pub fn estimate_cost(provider: &str, model: &str, prompt_tokens: u64, completion_tokens: u64) -> f64 {
  if provider.eq_ignore_ascii_case("ollama") {
    return 0.0;
  }
  let Some((input, output)) = pricing(model) else {
    return 0.0;
  };
  (prompt_tokens as f64 / 1_000_000.0) * input + (completion_tokens as f64 / 1_000_000.0) * output
}

pub fn finalize_metrics(
  provider: &str,
  model: &str,
  prompt_chars: usize,
  output_chars: usize,
  started: Instant,
  first_token: Option<Instant>,
  usage: Option<Usage>,
) -> RunMetrics {
  let latency_ms = started.elapsed().as_millis() as u64;
  let ttft_ms = first_token
    .map(|at| at.duration_since(started).as_millis() as u64)
    .unwrap_or(latency_ms);
  let (prompt_tokens, completion_tokens, tokens_estimated) = match usage {
    Some(usage)
      if usage.prompt_tokens.is_some() && usage.completion_tokens.is_some() =>
    {
      (
        usage.prompt_tokens.unwrap_or_default(),
        usage.completion_tokens.unwrap_or_default(),
        false,
      )
    }
    _ => (
      estimate_prompt_tokens(prompt_chars),
      estimate_output_tokens(output_chars),
      true,
    ),
  };
  let cost_usd = estimate_cost(provider, model, prompt_tokens, completion_tokens);
  RunMetrics {
    provider: provider.to_string(),
    model: model.to_string(),
    output_chars,
    output_tokens: completion_tokens,
    prompt_tokens,
    total_tokens: prompt_tokens + completion_tokens,
    ttft_ms,
    latency_ms,
    cost_usd,
    tokens_estimated,
  }
}

pub fn prompt_chars(messages: &[super::ChatMessage]) -> usize {
  messages.iter().map(|m| m.content.chars().count()).sum()
}
