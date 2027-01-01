mod adapter;
mod bindings;
mod commands;
mod events;
#[cfg(feature = "mcp-bridge")]
mod inspection;
mod lifecycle;

use julka_core::acp::{Supervisor, WarmLauncher};
use julka_core::forge_tokens::TokenCommand;
use julka_core::forges::{GitHubConnector, GitOrigin, ProjectForge};
use julka_core::process::SystemProcessRunner;
use std::error::Error;
use std::sync::Arc;

use julka_core::projects::SqliteProjects;
use julka_core::storage::Database;
use julka_core::tasks::{SqliteConversations, SqliteTasks};
use tauri::{App, Manager};

const DATABASE_FILE: &str = "julka.db";

pub fn run() {
    let builder = bindings::builder();
    #[cfg(debug_assertions)]
    if let Err(error) = builder.export(bindings::typescript(), bindings::BINDINGS_PATH) {
        eprintln!("TypeScript bindings were not exported: {error}");
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    #[cfg(feature = "mcp-bridge")]
    let app = inspection::with_bridge(app);
    app.invoke_handler(builder.invoke_handler())
        .on_window_event(lifecycle::keep_running_when_closed)
        .on_menu_event(lifecycle::on_menu)
        .setup(move |app| {
            #[cfg(feature = "mcp-bridge")]
            inspection::allow_bridge(app)?;
            builder.mount_events(app);
            let database = open_database(app).map_err(|error| error.to_string());
            let conversations = Arc::new(commands::AppConversations::new(
                database.clone().map(SqliteConversations::new),
            ));
            let (supervisor, updates) = Supervisor::new(
                WarmLauncher::new(SystemProcessRunner::default()),
                conversations.clone(),
            );
            app.manage(conversations);
            app.manage::<commands::AppSupervisor>(supervisor);
            app.manage(adapter::AppClaude::default());
            adapter::install_adapter(app.handle().clone());
            app.manage(commands::AppProjects::new(database.clone().map(
                |database| -> Box<dyn commands::ProjectStore> {
                    Box::new(SqliteProjects::new(database))
                },
            )));
            app.manage(commands::AppTasks::new(database.map(
                |database| -> Box<dyn commands::TaskStore> { Box::new(SqliteTasks::new(database)) },
            )));
            app.manage::<commands::AppForge>(ProjectForge::new(
                GitOrigin,
                GitHubConnector::new(TokenCommand::gh()),
            ));
            tauri::async_runtime::spawn(events::publish_updates(app.handle().clone(), updates));
            #[cfg(target_os = "macos")]
            lifecycle::ask_before_quitting_from_the_menu(app)?;
            if let Err(error) = lifecycle::add_tray(app) {
                eprintln!("Julka has no tray icon, closing the window quits: {error}");
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(lifecycle::on_run);
}

fn open_database(app: &App) -> Result<Database, Box<dyn Error>> {
    let data = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data)?;
    Ok(Database::open(&data.join(DATABASE_FILE))?)
}
