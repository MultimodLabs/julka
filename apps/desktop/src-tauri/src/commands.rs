use julka_core::acp::{Supervisor, WarmLauncher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use julka_core::agent::{
    AgentLaunch, ConversationLog, Owner, PastSession, RecordError, RunningSession, SessionId,
    SessionOrder,
};
use julka_core::forge_tokens::TokenCommand;
use julka_core::forges::{
    ForgeAddress, GitHubConnector, GitOrigin, ProjectForge, PullRequest, Ticket,
};
use julka_core::process::SystemProcessRunner;
use julka_core::projects::{
    GitWorktreeManager, GitWorktrees, Project, ProjectRepository, ProjectTickets, TicketLinks,
    TicketPlan, Worktree, WorktreeManager, WorktreeWork, plan_ticket_worktree,
};
use julka_core::providers::AgentProfile;
use julka_core::runs::TaskRunner;
use julka_core::tasks::{SqliteConversations, Stage, Task, TaskId, TaskRepository};
use tauri::{Manager, State};

use crate::adapter::AppClaude;

pub type AppSupervisor = Supervisor<WarmLauncher<SystemProcessRunner>>;

pub type AppForge = ProjectForge<GitOrigin, GitHubConnector<TokenCommand>>;

pub trait ProjectStore: ProjectRepository + TicketLinks + Send + Sync {}

impl<T: ProjectRepository + TicketLinks + Send + Sync> ProjectStore for T {}

type Repository = Box<dyn ProjectStore>;

pub trait TaskStore: TaskRepository + Send + Sync {}

impl<T: TaskRepository + Send + Sync> TaskStore for T {}

pub struct AppTasks(Result<Box<dyn TaskStore>, String>);

impl AppTasks {
    pub fn new(opened: Result<Box<dyn TaskStore>, String>) -> Self {
        Self(opened)
    }

    fn repository(&self) -> Result<&dyn TaskStore, String> {
        self.0.as_deref().map_err(Clone::clone)
    }
}

pub struct AppConversations(Result<SqliteConversations, String>);

impl AppConversations {
    pub fn new(opened: Result<SqliteConversations, String>) -> Self {
        Self(opened)
    }

    fn repository(&self) -> Result<&SqliteConversations, String> {
        self.0.as_ref().map_err(Clone::clone)
    }
}

impl ConversationLog for AppConversations {
    fn record(
        &self,
        owner: Owner,
        agent_conversation_id: &str,
        working_dir: &Path,
    ) -> Result<(), RecordError> {
        self.repository().map_err(RecordError::from)?.record(
            owner,
            agent_conversation_id,
            working_dir,
        )
    }
}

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
        owner: None,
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
pub async fn start_task(
    supervisor: State<'_, AppSupervisor>,
    claude: State<'_, AppClaude>,
    tasks: State<'_, AppTasks>,
    conversations: State<'_, Arc<AppConversations>>,
    session: SessionId,
    task: TaskId,
) -> Result<(), String> {
    let runner = TaskRunner {
        tasks: tasks.repository()?,
        conversations: conversations.repository()?,
        supervisor: &supervisor,
        agent: &claude.current(),
    };
    runner
        .start(session, task)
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
    worktrees: Vec<WorktreeWork>,
    sessions: Vec<PastSession>,
}

#[tauri::command]
#[specta::specta]
pub async fn list_sessions(
    supervisor: State<'_, AppSupervisor>,
    claude: State<'_, AppClaude>,
    app: tauri::AppHandle,
    working_dir: String,
) -> Result<ProjectHistory, String> {
    let launch = AgentLaunch::in_dir(&working_dir);
    let project = PathBuf::from(&working_dir);
    let worktrees = tauri::async_runtime::spawn_blocking(move || {
        let git = GitWorktreeManager::default();
        tickets(&git, app.state::<AppProjects>().repository()?)
            .work(&project)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    let folders: Vec<PathBuf> = worktrees
        .iter()
        .map(|work| work.worktree.path.clone())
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

#[tauri::command(async)]
#[specta::specta]
pub fn list_tasks(tasks: State<'_, AppTasks>, project: String) -> Result<Vec<Task>, String> {
    tasks
        .repository()?
        .list(&project)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn list_archived_tasks(
    tasks: State<'_, AppTasks>,
    project: String,
) -> Result<Vec<Task>, String> {
    tasks
        .repository()?
        .list_archived(&project)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn create_task(
    tasks: State<'_, AppTasks>,
    project: String,
    title: String,
    objective: String,
) -> Result<Task, String> {
    tasks
        .repository()?
        .create(&project, &title, &objective)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn import_ticket(
    tasks: State<'_, AppTasks>,
    project: String,
    ticket: Ticket,
) -> Result<Task, String> {
    tasks
        .repository()?
        .import(&project, &ticket)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn update_task(
    tasks: State<'_, AppTasks>,
    task: TaskId,
    title: String,
    objective: String,
) -> Result<(), String> {
    tasks
        .repository()?
        .update(task, &title, &objective)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn move_task(
    tasks: State<'_, AppTasks>,
    task: TaskId,
    stage: Stage,
    above: Option<TaskId>,
    below: Option<TaskId>,
) -> Result<(), String> {
    tasks
        .repository()?
        .move_to(task, stage, above, below)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn archive_task(tasks: State<'_, AppTasks>, task: TaskId) -> Result<(), String> {
    tasks
        .repository()?
        .archive(task)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn unarchive_task(tasks: State<'_, AppTasks>, task: TaskId) -> Result<(), String> {
    tasks
        .repository()?
        .unarchive(task)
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
