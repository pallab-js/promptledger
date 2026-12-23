# Contributing

## Setup

```bash
npm install
npm run dev        # frontend dev server on :1420
cargo check        # from src-tauri/
```

The Tauri CLI is not required for builds; use `cargo check`, `cargo test`, or `cargo run` from `src-tauri/`.

## Rules

Follow `AGENTS.md`: TypeScript strict mode, React function components, Tailwind via `cn()`, Rust edition 2021 with `Result` handling (no `.unwrap()` in production paths), conventional commits, no secrets.

Useful checks:

```bash
npm run typecheck
npm run build          # tsc, vite build, cargo build --release
cargo test              # from src-tauri/
cargo clippy --all-targets
```

## Architecture

- `src/` — React frontend. Features live in `src/features/<name>`; IPC wrappers are in `src/lib/ipc.ts`.
- `src-tauri/src/commands/` — Tauri command handlers returning `Result<T, String>`.
- `src-tauri/src/db/` — SQLite schema (`schema.sql`) and queries; migrations run on startup with WAL and foreign keys enabled.
- `src-tauri/src/fixtures/` — fixture parsing, export/import, and redaction behavior.
- `src-tauri/src/providers/` — LLM streaming adapters.
- `src-tauri/src/redaction/` — shared secret redaction rules.

## Schema changes

Edit `src-tauri/src/db/schema.sql`; the migration runner applies it via `include_str!` and adds missing columns for existing databases. Add tables such as `suites` and `suite_runs` in the same file.

## Fixtures

Fixtures bundle endpoints, prompts, runs, and regression suites. JSON is a single object with `version`, `kind`, `exported_at`, and arrays for each collection. JSONL is one JSON object per line with a `type` of `endpoint`, `prompt`, `run`, or `suite`.

Example JSON bundle:

```json
{
  "version": 1,
  "kind": "promptledger-fixtures",
  "exported_at": "2026-01-01T00:00:00.000Z",
  "endpoints": [],
  "prompts": [
    { "id": "p1", "title": "Greeting", "content": "Hello {{name}}", "variables": ["name"], "created_at": "...", "updated_at": "..." }
  ],
  "runs": [
    {
      "id": "r1", "prompt_id": "p1", "endpoint_id": "e1", "model": "gpt-4o",
      "params": "{}", "output": "Hello Ada", "latency_ms": 42, "provider": "openai",
      "prompt_tokens": 5, "completion_tokens": 2, "ttft_ms": 10, "cost_usd": 0.001,
      "redacted_count": 0, "created_at": "..."
    }
  ],
  "suites": [
    { "id": "s1", "name": "Nightly", "description": "", "tags": ["nightly"], "run_ids": ["r1"], "created_at": "..." }
  ]
}
```

The redaction toggle applies to exported text and to imported text. Imports upserts by id, generates ids when omitted, and skips runs whose prompt is absent from the fixture. Suites link to imported run ids. The Rust commands are `export_fixtures`, `import_fixtures`, `fixture_summary`, `list_suites`, `create_suite`, and `delete_suite`; frontend wrappers are in `src/lib/ipc.ts`.

## Keyboard shortcuts

- `Ctrl/Cmd+K` opens the command palette; `Esc` closes it.
- `ArrowUp` / `ArrowDown` move through commands, and `Enter` selects the highlighted command.
- The palette is available from the header button at any time.

## Testing and commits

Run `npm run typecheck`, `cargo test`, and `npm run build` before opening a pull request. Use conventional commits (for example `feat(fixtures): add JSON/JSONL import and export`) and never commit secrets or keys.
