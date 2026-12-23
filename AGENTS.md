# PromptLedger Agent Rules

Strict coding rules for all contributors and agents:

1. TypeScript: `strict` enabled. No `any`, no `// @ts-ignore`, no non-null assertions unless unavoidable.
2. React: function components only, `react-jsx` runtime, named exports preferred over default exports.
3. Styling: Tailwind CSS via the `cn()` utility from `@/lib/utils`; no arbitrary values where a design token exists.
4. Rust: edition 2021, clippy-clean, all fallible paths return `Result`; no `.unwrap()` in production paths.
5. Tauri commands: return `Result<T, String>`, registered in `src/commands/mod.rs`, with matching entries in `capabilities/default.json`.
6. Database: schema changes go in `src/db/schema.sql` and are applied by the migration runner; WAL mode enforced in `db::init`.
7. No comments unless requested by the user.
8. Commits: conventional commits; never commit secrets or keys.
9. Files: one concern per file; keep modules small.
