use julka_core::acp::{Supervisor, WarmLauncher};
use std::path::{Path, PathBuf};

use julka_core::agent::{AgentLaunch, PastSession, RunningSession, SessionId, SessionOrder};
use julka_core::forge_tokens::TokenCommand;
use julka_core::forges::{
    ForgeAddress, GitHubConnector, GitOrigin, ProjectForge, PullRequest, Ticket,
};
use julka_core::process::SystemProcessRunner;
use julka_core::projects::{
    GitWorktreeManager, GitWorktrees, Project, ProjectRepository, ProjectTickets, TicketLinks,
    TicketPlan, TicketWork, Worktree, WorktreeManager, WorktreeSource, plan_ticket_worktree,
};
use julka_core::providers::AgentProfile;
use tauri::State;

use crate::adapter::AppClaude;

pub type AppSupervisor = Supervisor<WarmLauncher<SystemProcessRunner>>;

pub type AppForge = ProjectForge<GitOrigin, GitHubConnector<TokenCommand>>;

pub trait ProjectStore: ProjectRepository + TicketLinks + Send + Sync {}

impl<T: ProjectRepository + TicketLinks + Send + Sync> ProjectStore for T {}

type Repository = Box<dyn ProjectStore>;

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
    claude: State<'_, AppClaude>,
    session: SessionId,
    project: String,
    working_dir: String,
    resume: Option<String>,
) -> Result<(), String> {
    let launch = AgentLaunch {
        project: project.into(),
        resume_session: resume,
        ..AgentLaunch::in_dir(working_dir)
    };
    let claude = claude.current();
    supervisor
        .start(
            session,
            &claude.command(&launch),
            claude.session_setup(&launch),
        )
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn running_sessions(supervisor: State<'_, AppSupervisor>) -> Vec<RunningSession> {
    supervisor.running()
}

#[derive(serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectHistory {
    worktrees: Vec<Worktree>,
    sessions: Vec<PastSession>,
}

#[tauri::command]
#[specta::specta]
pub async fn list_sessions(
    supervisor: State<'_, AppSupervisor>,
    claude: State<'_, AppClaude>,
    working_dir: String,
) -> Result<ProjectHistory, String> {
    let launch = AgentLaunch::in_dir(&working_dir);
    let project = PathBuf::from(&working_dir);
    let worktrees = tauri::async_runtime::spawn_blocking(move || GitWorktrees.worktrees(&project))
        .await
        .map_err(|error| error.to_string())?;
    let folders: Vec<PathBuf> = worktrees
        .iter()
        .map(|worktree| worktree.path.clone())
        .collect();
    let sessions = supervisor
        .list_sessions(&claude.current().command(&launch), &folders)
        .await
        .map_err(|error| error.to_string())?;
    Ok(ProjectHistory {
        worktrees,
        sessions,
    })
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

#[tauri::command]
#[specta::specta]
pub async fn project_forge(
    forge: State<'_, AppForge>,
    path: String,
) -> Result<Option<ForgeAddress>, String> {
    Ok(forge.locate(Path::new(&path)).await)
}

#[tauri::command]
#[specta::specta]
pub async fn forge_tickets(
    forge: State<'_, AppForge>,
    path: String,
) -> Result<Vec<Ticket>, String> {
    forge
        .tickets(Path::new(&path))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn forge_pull_requests(
    forge: State<'_, AppForge>,
    path: String,
) -> Result<Vec<PullRequest>, String> {
    forge
        .pull_requests(Path::new(&path))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn plan_ticket(path: String, number: u32, title: String) -> Result<TicketPlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        plan_ticket_worktree(Path::new(&path), number, &title)
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn open_ticket(
    projects: State<'_, AppProjects>,
    path: String,
    number: u32,
    title: String,
    base: String,
    branch: String,
) -> Result<Worktree, String> {
    let git = GitWorktreeManager::default();
    tickets(&git, projects.repository()?)
        .start(Path::new(&path), number, &title, &base, &branch)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn remove_worktree(path: String, folder: String) -> Result<(), String> {
    GitWorktreeManager::default()
        .remove(Path::new(&path), Path::new(&folder))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn ticket_work(
    projects: State<'_, AppProjects>,
    path: String,
) -> Result<Vec<TicketWork>, String> {
    let git = GitWorktreeManager::default();
    tickets(&git, projects.repository()?)
        .work(Path::new(&path))
        .map_err(|error| error.to_string())
}

fn tickets<'a>(
    git: &'a GitWorktreeManager,
    links: &'a Repository,
) -> ProjectTickets<'a, GitWorktreeManager, GitWorktrees, dyn ProjectStore> {
    ProjectTickets {
        git,
        worktrees: &GitWorktrees,
        links: links.as_ref(),
    }
}
