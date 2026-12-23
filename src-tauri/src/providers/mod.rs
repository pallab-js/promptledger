//! LLM endpoint providers.

pub mod anthropic;
pub mod common;
pub mod ollama;
pub mod openai;

use futures_util::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
  OpenAI,
  Anthropic,
  Ollama,
}

impl ProviderKind {
  pub fn parse(value: &str) -> Result<Self, String> {
    let normalized = value.trim().to_lowercase().replace(['_', '-'], "");
    match normalized.as_str() {
      "openai" | "openaicompatible" => Ok(Self::OpenAI),
      "anthropic" | "anthropiccompatible" => Ok(Self::Anthropic),
      "ollama" => Ok(Self::Ollama),
      _ => Err(format!("unsupported provider: {value}")),
    }
  }

  pub fn as_str(self) -> &'static str {
    match self {
      Self::OpenAI => "openai",
      Self::Anthropic => "anthropic",
      Self::Ollama => "ollama",
    }
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
  pub role: String,
  pub content: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunParams {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub temperature: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_tokens: Option<u32>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub top_p: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stop: Option<Vec<String>>,
  #[serde(flatten)]
  pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct RunRequest {
  pub endpoint: String,
  pub model: String,
  pub messages: Vec<ChatMessage>,
  pub params: RunParams,
  pub api_key: Option<String>,
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
pub struct Usage {
  pub prompt_tokens: Option<u64>,
  pub completion_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunMetrics {
  pub provider: String,
  pub model: String,
  pub output_chars: usize,
  pub output_tokens: u64,
  pub prompt_tokens: u64,
  pub total_tokens: u64,
  pub ttft_ms: u64,
  pub latency_ms: u64,
  pub cost_usd: f64,
  pub tokens_estimated: bool,
}

pub enum StreamChunk {
  Delta { text: String },
  Done(RunMetrics),
}

pub trait Provider: Send + Sync {
  fn run_stream(
    &self,
    req: RunRequest,
  ) -> Pin<Box<dyn Stream<Item = Result<StreamChunk, String>> + Send>>;
}

pub fn build_provider(kind: &str) -> Result<Box<dyn Provider>, String> {
  Ok(match ProviderKind::parse(kind)? {
    ProviderKind::OpenAI => Box::new(openai::OpenAIProvider),
    ProviderKind::Anthropic => Box::new(anthropic::AnthropicProvider),
    ProviderKind::Ollama => Box::new(ollama::OllamaProvider),
  })
}
