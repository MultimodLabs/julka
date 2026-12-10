use std::time::Duration;

use serde::Serialize;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager, RunEvent, State, Window, WindowEvent};
use tauri_specta::Event;

use crate::commands::AppSupervisor;

const MAIN_WINDOW: &str = "main";
const TRAY: &str = "main";
const SHOW: &str = "show";
const QUIT: &str = "quit";
#[cfg(target_os = "macos")]
const QUIT_SHORTCUT: &str = "CmdOrCtrl+Q";
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct QuitRequested;

pub fn add_tray(app: &App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, SHOW, "Show Julka", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit Julka", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let tray = TrayIconBuilder::with_id(TRAY).tooltip("Julka").menu(&menu);
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    };
    tray.build(app)?;
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn ask_before_quitting_from_the_menu(app: &App) -> tauri::Result<()> {
    use tauri::menu::MenuItemKind;

    let menu = Menu::default(app.handle())?;
    if let Some(MenuItemKind::Submenu(application)) = menu.items()?.into_iter().next() {
        if let Some(quit) = application.items()?.pop() {
            application.remove(&quit)?;
        }
        application.append(&MenuItem::with_id(
            app,
            QUIT,
            "Quit Julka",
            true,
            Some(QUIT_SHORTCUT),
        )?)?;
    }
    app.set_menu(menu)?;
    Ok(())
}

pub fn on_menu(app: &AppHandle, event: MenuEvent) {
    match event.id.as_ref() {
        SHOW => show_window(app),
        QUIT => ask_to_quit(app),
        _ => {}
    }
}

pub fn keep_running_when_closed(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.app_handle().tray_by_id(TRAY).is_some()
    {
        api.prevent_close();
        let _ = window.hide();
    }
}

pub fn on_run(app: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::Exit => stop_agents(app),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(app),
        _ => {}
    }
}

#[tauri::command]
#[specta::specta]
pub async fn quit(app: AppHandle, supervisor: State<'_, AppSupervisor>) -> Result<(), String> {
    shut_down(&supervisor).await;
    app.exit(0);
    Ok(())
}

fn stop_agents(app: &AppHandle) {
    let supervisor = app.state::<AppSupervisor>();
    tauri::async_runtime::block_on(shut_down(&supervisor));
}

async fn shut_down(supervisor: &AppSupervisor) {
    if !supervisor.shutdown(SHUTDOWN_GRACE).await {
        eprintln!("Some agents did not stop in time before Julka quit");
    }
}

fn ask_to_quit(app: &AppHandle) {
    show_window(app);
    if let Err(error) = QuitRequested.emit(app) {
        eprintln!("The window was not asked to quit: {error}");
    }
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
