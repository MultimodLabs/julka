use julka_core::acp::Supervisor;
use std::path::Path;

use julka_core::agent::{AgentLaunch, PastSession, SessionId, SessionOrder};
use julka_core::process::SystemProcessRunner;
use julka_core::projects::{Project, ProjectRepository};
use julka_core::providers::AgentProfile;
use julka_core::providers::claude::ClaudeAcp;
use tauri::State;

pub type AppSupervisor = Supervisor<SystemProcessRunner>;

type Repository = Box<dyn ProjectRepository + Send + Sync>;

pub struct AppProjects(Result<Repository, String>);

impl AppProjects {
    pub fn new(opened: Result<Repository, String>) -> Self {
        Self(opened)
    }

    fn repository(&self) -> Result<&Repository, String> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

#[tauri::command]
#[specta::specta]
pub async fn start_session(
    supervisor: State<'_, AppSupervisor>,
    session: SessionId,
    working_dir: String,
    resume: Option<String>,
) -> Result<(), String> {
    let launch = AgentLaunch {
        resume_session: resume,
        ..AgentLaunch::in_dir(working_dir)
    };
    supervisor
        .start(
            session,
            &ClaudeAcp.command(&launch),
            ClaudeAcp.session_setup(&launch),
        )
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn list_sessions(
    supervisor: State<'_, AppSupervisor>,
    working_dir: String,
) -> Result<Vec<PastSession>, String> {
    let launch = AgentLaunch::in_dir(&working_dir);
    supervisor
        .list_sessions(&ClaudeAcp.command(&launch), Path::new(&working_dir))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn order_session(
    supervisor: State<'_, AppSupervisor>,
    session: SessionId,
    order: SessionOrder,
) -> Result<(), String> {
    supervisor
        .order(session, order)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_projects(projects: State<'_, AppProjects>) -> Result<Vec<Project>, String> {
    projects
        .repository()?
        .list()
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn add_project(projects: State<'_, AppProjects>, path: String) -> Result<Project, String> {
    projects
        .repository()?
        .add(&path)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn remove_project(projects: State<'_, AppProjects>, path: String) -> Result<(), String> {
    projects
        .repository()?
        .remove(&path)
        .map_err(|error| error.to_string())
}
