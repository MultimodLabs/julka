use std::path::PathBuf;
use std::sync::RwLock;

use julka_core::agent::AgentLaunch;
use julka_core::providers::AgentProfile;
use julka_core::providers::claude::{ADAPTER_PACKAGE, ClaudeAcp};
use julka_core::providers::npm::{Npm, PackageStore};
use tauri::{AppHandle, Manager};

use crate::commands::AppSupervisor;

const ADAPTERS_DIR: &str = "adapters";

#[derive(Default)]
pub struct AppClaude(RwLock<ClaudeAcp>);

impl AppClaude {
    pub fn current(&self) -> ClaudeAcp {
        self.0
            .read()
            .map(|claude| claude.clone())
            .unwrap_or_default()
    }

    fn replace(&self, claude: ClaudeAcp) {
        if let Ok(mut current) = self.0.write() {
            *current = claude;
        }
    }
}

pub fn install_adapter(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let installing = app.clone();
        let installed =
            tauri::async_runtime::spawn_blocking(move || installed_adapter(&installing)).await;
        match installed
            .map_err(|error| error.to_string())
            .and_then(|entry| entry)
        {
            Ok(entry) => app
                .state::<AppClaude>()
                .replace(ClaudeAcp::installed(entry)),
            Err(error) => eprintln!("Claude keeps running through npx: {error}"),
        }
        let launch = AgentLaunch::in_dir(std::env::temp_dir());
        let command = app.state::<AppClaude>().current().command(&launch);
        app.state::<AppSupervisor>().warm_up(&command);
    });
}

fn installed_adapter(app: &AppHandle) -> Result<PathBuf, String> {
    let npm = which::which("npm").map_err(|error| error.to_string())?;
    let root = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join(ADAPTERS_DIR);
    PackageStore::new(root, &Npm::new(npm))
        .ensure(&ADAPTER_PACKAGE)
        .map_err(|error| error.to_string())
}
