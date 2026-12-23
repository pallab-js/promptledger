use std::sync::{Arc, Mutex};
use rusqlite::Connection;
use tauri::Manager;

pub struct DbPool(pub Mutex<Connection>);

pub mod migrations;
pub mod queries;

pub fn init(handle: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
  let path = handle
    .path()
    .app_data_dir()
    .unwrap_or_default();
  std::fs::create_dir_all(&path)?;
  let db_path = path.join("promptledger.sqlite");
  let conn = Connection::open(&db_path)?;
  conn.pragma_update(None, "journal_mode", "WAL")?;
  conn.pragma_update(None, "foreign_keys", "ON")?;
  migrations::run(&conn)?;
  handle.manage(Arc::new(DbPool(Mutex::new(conn))));
  Ok(())
}
