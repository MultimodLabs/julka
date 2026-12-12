mod bases;
mod naming;
mod project;
mod repository;
mod sqlite;
mod ticket_links;
mod ticket_worktree;
mod worktree_manager;
mod worktrees;

pub use bases::default_base;
pub use naming::{ticket_branch, worktree_path};
pub use project::Project;
pub use repository::{ProjectRepository, StorageError};
pub use sqlite::SqliteProjects;
pub use ticket_links::{TicketBranch, TicketLinks};
pub use ticket_worktree::{TicketPlan, open_ticket_worktree, plan_ticket_worktree};
pub use worktree_manager::{
    GitWorktreeManager, NewWorktree, RemoteBranches, WorktreeError, WorktreeManager,
};
pub use worktrees::{GitWorktrees, Worktree, WorktreeSource};
