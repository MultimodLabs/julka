use specta_typescript::Typescript;
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::commands;
use crate::events::SessionsUpdated;
use crate::lifecycle::{self, QuitRequested};

pub const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/bindings.ts");

pub fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::start_session,
            commands::start_task,
            commands::running_sessions,
            commands::list_sessions,
            commands::order_session,
            commands::list_projects,
            commands::add_project,
            commands::remove_project,
            commands::list_tasks,
            commands::list_archived_tasks,
            commands::create_task,
            commands::import_ticket,
            commands::update_task,
            commands::move_task,
            commands::archive_task,
            commands::unarchive_task,
            commands::project_forge,
            commands::forge_tickets,
            commands::forge_pull_requests,
            commands::plan_ticket,
            commands::open_ticket,
            commands::remove_worktree,
            lifecycle::quit
        ])
        .events(collect_events![SessionsUpdated, QuitRequested])
        .disable_serde_phases()
}

pub fn typescript() -> Typescript {
    Typescript::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_bindings_match_the_rust_types() {
        let fresh = std::env::temp_dir().join(format!("julka-bindings-{}.ts", std::process::id()));
        builder().export(typescript(), &fresh).unwrap();
        if std::env::var_os("JULKA_UPDATE_BINDINGS").is_some() {
            std::fs::copy(&fresh, BINDINGS_PATH).unwrap();
        }

        let committed = std::fs::read_to_string(BINDINGS_PATH).unwrap();
        let exported = std::fs::read_to_string(&fresh).unwrap();
        std::fs::remove_file(fresh).unwrap();

        assert!(
            committed == exported,
            "src/lib/bindings.ts is out of date: run `JULKA_UPDATE_BINDINGS=1 cargo test -p julka` or `pnpm dev`"
        );
    }
}
