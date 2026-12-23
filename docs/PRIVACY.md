# Privacy

PromptLedger is local-first. Prompts, runs, evaluations, endpoints, and regression suites are stored in a SQLite database on the user's machine (`app_data_dir/promptledger.sqlite`).

- No telemetry is collected.
- No data is sent to any remote server unless the user configures an LLM endpoint and explicitly triggers a run.
- API keys are never stored; only the environment variable name referencing them is kept.
- Logs and ledger entries are redacted before being written or displayed.

## Fixture export and import

The Fixtures view can export and import local JSON or JSONL files containing endpoints, prompts, runs, and regression suites.

- Export writes a file to the user's chosen download location. The file never leaves the machine unless the user shares it.
- Import reads a selected or dropped file and writes rows into the local SQLite database. Importing is an upsert by id; ids present in the database are reused, and missing ids are generated.
- The redaction toggle redacts recognized secrets (API keys, bearer tokens, emails, JWTs, and similar patterns) in exported text and in imported text before it is stored. When it is off, fixture text is stored as provided.
- Fixtures may include endpoint base URLs and environment variable names, but never secret key values. Review an exported file before sharing it, because prompts and outputs can themselves contain sensitive content.
- Importing can modify existing rows that share an id. Use a copy of the database or a fixture that does not collide with local data if preservation is required.

## Data retention

Data remains until the user deletes it through the application or removes the database file. There is no automatic upload, sync, or remote backup.
