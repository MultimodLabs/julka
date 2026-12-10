mod bindings;
mod commands;
mod events;
#[cfg(feature = "mcp-bridge")]
mod inspection;

use julka_core::acp::Supervisor;
use julka_core::process::SystemProcessRunner;
use std::error::Error;

use julka_core::projects::{ProjectRepository, SqliteProjects};
use tauri::{App, Manager};

const DATABASE_FILE: &str = "julka.db";

pub fn run() {
    let builder = bindings::builder();
    #[cfg(debug_assertions)]
    if let Err(error) = builder.export(bindings::typescript(), bindings::BINDINGS_PATH) {
        eprintln!("TypeScript bindings were not exported: {error}");
    }
    let app = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(feature = "mcp-bridge")]
    let app = inspection::with_bridge(app);
    app.invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            #[cfg(feature = "mcp-bridge")]
            inspection::allow_bridge(app)?;
            builder.mount_events(app);
            let (supervisor, updates) = Supervisor::new(SystemProcessRunner::default());
            app.manage::<commands::AppSupervisor>(supervisor);
            let projects = open_projects(app).map_err(|error| error.to_string());
            app.manage(commands::AppProjects::new(projects));
            tauri::async_runtime::spawn(events::publish_updates(app.handle().clone(), updates));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn open_projects(app: &App) -> Result<Box<dyn ProjectRepository + Send + Sync>, Box<dyn Error>> {
    let data = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data)?;
    Ok(Box::new(SqliteProjects::open(&data.join(DATABASE_FILE))?))
}
