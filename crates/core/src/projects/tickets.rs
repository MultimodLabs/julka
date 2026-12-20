use std::fmt;
use std::path::Path;

use super::{
    RemoteBranches, TicketLinks, Worktree, WorktreeError, WorktreeManager, WorktreeSource,
    WorktreeWork, open_ticket_worktree, worktree_work,
};
use crate::storage::StorageError;

#[derive(Debug)]
pub enum TicketError {
    Worktree(WorktreeError),
    Storage(StorageError),
}

impl fmt::Display for TicketError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Worktree(error) => error.fmt(formatter),
            Self::Storage(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for TicketError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Worktree(error) => Some(error),
            Self::Storage(error) => Some(error),
        }
    }
}

impl From<WorktreeError> for TicketError {
    fn from(error: WorktreeError) -> Self {
        Self::Worktree(error)
    }
}

pub struct ProjectTickets<'a, G, S, L: ?Sized> {
    pub git: &'a G,
    pub worktrees: &'a S,
    pub links: &'a L,
}

impl<G, S, L> ProjectTickets<'_, G, S, L>
where
    G: RemoteBranches + WorktreeManager + Sync,
    S: WorktreeSource + Sync,
    L: TicketLinks + Sync + ?Sized,
{
    pub async fn start(
        &self,
        project: &Path,
        ticket: u32,
        title: &str,
        base: &str,
        branch: &str,
    ) -> Result<Worktree, TicketError> {
        let worktrees = self.worktrees.worktrees(project);
        let worktree = open_ticket_worktree(self.git, project, &worktrees, base, branch).await?;
        self.links
            .link_ticket(&project.to_string_lossy(), ticket, branch, title)
            .map_err(TicketError::Storage)?;
        Ok(worktree)
    }

    pub fn work(&self, project: &Path) -> Result<Vec<WorktreeWork>, TicketError> {
        let links = self
            .links
            .ticket_branches(&project.to_string_lossy())
            .map_err(TicketError::Storage)?;
        Ok(worktree_work(&links, self.worktrees.worktrees(project)))
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::projects::{
        GitWorktreeManager, GitWorktrees, ProjectRepository, SqliteProjects, TicketBranch,
        TicketLabel,
    };
    use crate::storage::Database;
    use crate::testing::git;

    fn shop() -> (TempDir, PathBuf, SqliteProjects) {
        let root = TempDir::new().unwrap();
        let base = dunce::canonicalize(root.path()).unwrap();
        let upstream = base.join("upstream");
        std::fs::create_dir(&upstream).unwrap();
        git(&upstream, &["init", "-q", "-b", "main"]);
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "start"]);
        git(&base, &["clone", "-q", upstream.to_str().unwrap(), "shop"]);
        let project = base.join("shop");
        let store = SqliteProjects::new(Database::in_memory().unwrap());
        store.add(project.to_str().unwrap()).unwrap();
        (root, project, store)
    }

    fn tickets<'a>(
        git: &'a GitWorktreeManager,
        store: &'a SqliteProjects,
    ) -> ProjectTickets<'a, GitWorktreeManager, GitWorktrees, SqliteProjects> {
        ProjectTickets {
            git,
            worktrees: &GitWorktrees,
            links: store,
        }
    }

    #[tokio::test]
    async fn a_started_ticket_remembers_its_branch() {
        let (_root, project, store) = shop();
        let git = GitWorktreeManager::default();

        tickets(&git, &store)
            .start(&project, 7, "Cart", "main", "fix/#7-cart")
            .await
            .unwrap();

        assert_eq!(
            store.ticket_branches(project.to_str().unwrap()).unwrap(),
            vec![TicketBranch {
                ticket: 7,
                branch: "fix/#7-cart".into(),
                title: Some("Cart".into()),
            }]
        );
    }

    #[tokio::test]
    async fn a_ticket_that_cannot_be_opened_is_not_remembered() {
        let (_root, project, store) = shop();
        let git = GitWorktreeManager::default();

        let started = tickets(&git, &store)
            .start(&project, 7, "Cart", "release", "fix/#7-cart")
            .await;

        assert!(
            matches!(started, Err(TicketError::Worktree(_))),
            "{started:?}"
        );
        assert_eq!(
            store.ticket_branches(project.to_str().unwrap()).unwrap(),
            vec![]
        );
    }

    #[tokio::test]
    async fn a_started_ticket_works_in_its_worktree() {
        let (_root, project, store) = shop();
        let git = GitWorktreeManager::default();
        let tickets = tickets(&git, &store);
        let worktree = tickets
            .start(&project, 7, "Cart", "main", "fix/#7-cart")
            .await
            .unwrap();

        let work = tickets.work(&project).unwrap();

        assert_eq!(
            work.last(),
            Some(&WorktreeWork {
                worktree,
                ticket: Some(TicketLabel {
                    number: 7,
                    title: Some("Cart".into()),
                }),
            })
        );
    }

    #[tokio::test]
    async fn starting_a_ticket_again_reopens_its_worktree() {
        let (_root, project, store) = shop();
        let git = GitWorktreeManager::default();
        let tickets = tickets(&git, &store);
        let first = tickets
            .start(&project, 7, "Cart", "main", "fix/#7-cart")
            .await
            .unwrap();

        let again = tickets
            .start(&project, 7, "Cart", "main", "fix/#7-cart")
            .await;

        assert_eq!(again.unwrap().path, first.path);
    }

    #[test]
    fn ticket_errors_explain_themselves() {
        let refused = TicketError::Worktree(WorktreeError::Refused("no base".into()));
        let unavailable =
            TicketError::Storage(StorageError::Database(rusqlite::Error::InvalidQuery));

        assert_eq!(refused.to_string(), "git refused: no base");
        assert!(
            unavailable
                .to_string()
                .starts_with("Julka's data is unavailable")
        );
        assert!(refused.source().is_some() && unavailable.source().is_some());
    }
}
