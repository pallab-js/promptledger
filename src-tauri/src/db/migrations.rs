use rusqlite::Connection;

const SCHEMA: &str = include_str!("schema.sql");

pub fn run(conn: &Connection) -> Result<(), rusqlite::Error> {
  conn.execute_batch(SCHEMA)?;
  ensure_column(conn, "runs", "provider", "TEXT NOT NULL DEFAULT 'unknown'")?;
  ensure_column(conn, "runs", "prompt_tokens", "INTEGER NOT NULL DEFAULT 0")?;
  ensure_column(conn, "runs", "completion_tokens", "INTEGER NOT NULL DEFAULT 0")?;
  ensure_column(conn, "runs", "ttft_ms", "INTEGER NOT NULL DEFAULT 0")?;
  ensure_column(conn, "runs", "cost_usd", "REAL NOT NULL DEFAULT 0")?;
  ensure_column(conn, "runs", "redacted_count", "INTEGER NOT NULL DEFAULT 0")?;
  ensure_column(conn, "evaluations", "comparison_run_id", "TEXT")?;
  ensure_column(conn, "evaluations", "verdict", "TEXT")?;
  ensure_column(conn, "evaluations", "rubric_notes", "TEXT NOT NULL DEFAULT ''")?;
  ensure_column(conn, "evaluations", "tags", "TEXT NOT NULL DEFAULT '[]'")?;
  Ok(())
}

fn ensure_column(
  conn: &Connection,
  table: &str,
  column: &str,
  definition: &str,
) -> Result<(), rusqlite::Error> {
  let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
  let columns: Vec<String> = statement
    .query_map([], |row| row.get::<_, String>(1))?
    .collect::<Result<Vec<_>, _>>()?;
  if columns.iter().any(|existing| existing == column) {
    return Ok(());
  }
  conn.execute(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"), [])?;
  Ok(())
}
