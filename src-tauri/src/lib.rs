mod commands;
mod db;
mod fixtures;
mod providers;
mod redaction;

pub fn run() {
  use tauri::Manager;

  tauri::Builder::default()
    .invoke_handler(tauri::generate_handler![
      commands::ping,
      commands::prompt_create,
      commands::prompt_list,
      commands::prompt_get,
      commands::prompt_delete,
      commands::run_create,
      commands::run_list,
      commands::execute_run,
      commands::cancel_run,
      commands::redact_text,
      commands::evaluation_create,
      commands::evaluation_list,
      commands::evaluation_delete,
      commands::fixtures::export_fixtures,
      commands::fixtures::import_fixtures,
      commands::fixtures::fixture_summary,
      commands::fixtures::list_suites,
      commands::fixtures::delete_suite,
      commands::fixtures::create_suite,
    ])
    .setup(|app| {
      db::init(app.handle())?;
      app.manage(std::sync::Arc::new(commands::RunRegistry::default()));
      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
