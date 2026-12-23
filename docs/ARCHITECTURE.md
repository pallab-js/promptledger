# Architecture

PromptLedger is a Tauri 2 desktop application with a React frontend and a Rust backend backed by an embedded SQLite database.

## Layers

- Frontend (`src/`): Vite + React + Tailwind CSS. Thin UI layer that calls Tauri commands through typed wrappers in `src/lib/ipc.ts`.
- IPC (`src-tauri/src/commands/mod.rs`): Tauri command handlers registered via `generate_handler!`. Each command returns `Result<T, String>`.
- Database (`src-tauri/src/db/`): `rusqlite` connection stored as Tauri managed state (`DbPool`). `db::init` opens the database, enables WAL and foreign keys, and runs migrations from `schema.sql` via `include_str!`.
- Providers (`src-tauri/src/providers/`): `Provider` trait with streaming adapters for OpenAI-compatible chat completions, Anthropic-compatible messages, and Ollama chat/generate. Streams report deltas plus final metrics (latency, TTFT, token usage with token/char estimates, and estimated cost).
- Redaction (`src-tauri/src/redaction/mod.rs`): regex-based redaction for AWS/OpenAI/GitHub/Slack/Google keys, bearer tokens, JWTs, and emails. Returns the redacted text and a match count.
- Execution (`src-tauri/src/commands/mod.rs`): `execute_run` streams `run:chunk`, `run:done`, and `run:error` events, cancels via a `CancellationToken` in `RunRegistry`, redacts deltas and final output, and persists runs (including standalone runs) with metrics and redaction counts.
- Frontend (`src/features/runner`, `src/features/ledger`): prompt composer with model/param drawer and streaming output, plus a filterable ledger with metrics and redaction badges.

## Data model

`prompts`, `runs`, `evaluations`, and `endpoints` tables with foreign keys and indexes (see `src-tauri/src/db/schema.sql`). The `runs` table also stores provider, prompt/completion token counts, TTFT, cost, and redaction count; `db::migrations` adds these columns to existing databases.

## Security

No secrets are stored in plain text; API keys are referenced by environment variable name only (`endpoints.api_key_env`). Redaction is applied to logs and ledger output.

## Fixtures and suites

`src-tauri/src/fixtures/` serializes and imports endpoints, prompts, runs, and regression suites as JSON or JSONL. The `suites` and `suite_runs` tables (see `src-tauri/src/db/schema.sql`) store suite definitions and their run links. Fixture imports run in a transaction with deferred foreign-key checks and upsert by id. `src/features/fixtures` provides export/import, suite listing, and suite creation; `src/features/command-palette` provides the global `Ctrl/Cmd+K` palette.
