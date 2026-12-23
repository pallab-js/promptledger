//! PII / secret redaction utilities for logs and ledger entries.

use regex::Regex;
use std::sync::LazyLock;

struct Rule {
  label: &'static str,
  pattern: LazyLock<Regex>,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
  vec![
    Rule {
      label: "AWS_KEY",
      pattern: LazyLock::new(|| Regex::new(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b").expect("valid aws regex")),
    },
    Rule {
      label: "OPENAI_KEY",
      pattern: LazyLock::new(|| {
        Regex::new(r"\b(?:sk|rk|pk|proj)-[A-Za-z0-9_-]{20,}\b").expect("valid openai regex")
      }),
    },
    Rule {
      label: "GITHUB_TOKEN",
      pattern: LazyLock::new(|| {
        Regex::new(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b").expect("valid github regex")
      }),
    },
    Rule {
      label: "SLACK_TOKEN",
      pattern: LazyLock::new(|| {
        Regex::new(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b").expect("valid slack regex")
      }),
    },
    Rule {
      label: "GOOGLE_KEY",
      pattern: LazyLock::new(|| {
        Regex::new(r"\bAIza[0-9A-Za-z_-]{35}\b").expect("valid google regex")
      }),
    },
    Rule {
      label: "JWT",
      pattern: LazyLock::new(|| {
        Regex::new(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b")
          .expect("valid jwt regex")
      }),
    },
    Rule {
      label: "BEARER",
      pattern: LazyLock::new(|| {
        Regex::new(r"(?i)\b(bearer)\s+([A-Za-z0-9._~+/=-]{12,})")
          .expect("valid bearer regex")
      }),
    },
    Rule {
      label: "EMAIL",
      pattern: LazyLock::new(|| {
        Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b")
          .expect("valid email regex")
      }),
    },
  ]
});

pub fn redact(text: &str) -> (String, usize) {
  let mut redacted = text.to_string();
  let mut count = 0usize;
  for rule in RULES.iter() {
    let matches = rule.pattern.find_iter(&redacted).count();
    if matches == 0 {
      continue;
    }
    count += matches;
    redacted = rule
      .pattern
      .replace_all(&redacted, format!("[REDACTED:{}]", rule.label))
      .into_owned();
  }
  (redacted, count)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn redact_passthrough() {
    assert_eq!(redact("hello"), ("hello".to_string(), 0));
  }

  #[test]
  fn redacts_aws_key() {
    let (output, count) = redact("key AKIAABCDEFGHIJKLMNOP here");
    assert_eq!(count, 1);
    assert!(!output.contains("AKIA"));
    assert!(output.contains("[REDACTED:AWS_KEY]"));
  }

  #[test]
  fn redacts_bearer_token() {
    let (output, count) = redact("Authorization: Bearer abcdefghijklmnopqrstuvwxyz123456");
    assert_eq!(count, 1);
    assert!(output.contains("[REDACTED:BEARER]"));
  }

  #[test]
  fn redacts_email_and_jwt() {
    let (output, count) = redact("mail me at jane.doe@example.com or token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abc123def456ghi");
    assert_eq!(count, 2);
    assert!(!output.contains("example.com"));
    assert!(!output.contains("eyJhbGciOi"));
  }

  #[test]
  fn redacts_openai_key() {
    let (output, count) = redact("sk-abcdefghijklmnopqrstuvwxyz123456");
    assert_eq!(count, 1);
    assert!(output.contains("[REDACTED:OPENAI_KEY]"));
  }
}
