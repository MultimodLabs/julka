mod bases;
mod naming;
mod project;
mod repository;
mod sqlite;
mod ticket_links;
mod ticket_worktree;
mod tickets;
mod worktree_manager;
mod worktree_work;
mod worktrees;

pub use bases::{BranchPlace, branch_place, default_base};
pub use naming::{ticket_branch, ticket_of, worktree_path};
pub use project::Project;
pub use repository::{ProjectRepository, StorageError};
pub use sqlite::SqliteProjects;
pub use ticket_links::{TicketBranch, TicketLinks};
pub use ticket_worktree::{TicketPlan, open_ticket_worktree, plan_ticket_worktree};
pub use tickets::{ProjectTickets, TicketError};
pub use worktree_manager::{
    GitWorktreeManager, NewWorktree, RemoteBranches, WorktreeError, WorktreeManager,
};
pub use worktree_work::{TicketLabel, WorktreeWork, worktree_work};
pub use worktrees::{GitWorktrees, Worktree, WorktreeSource};
