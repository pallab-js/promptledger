# PromptLedger

Local-first LLM prompt evaluation and ledger application built with Tauri 2, React, Tailwind CSS, and SQLite.

## Project structure

- `src/` — React frontend (Vite + Tailwind + shadcn-style UI)
- `src-tauri/` — Rust backend (Tauri 2, rusqlite)
- `docs/` — Architecture, privacy, and contribution guides

## Development

```bash
npm run dev      # Start Vite dev server on :1420
npm run tauri    # Build & run Tauri app via cargo
npm run build    # Typecheck, build frontend, build Rust release
npm run typecheck # TypeScript check
```

## Caveats

- Tauri CLI is not installed; use `cargo check` / `cargo run` directly from `src-tauri/`.
- `rusqlite` with the `bundled` feature compiles SQLite from source (needs a C compiler).
- `cargo check` requires network access to fetch crates on first run.
