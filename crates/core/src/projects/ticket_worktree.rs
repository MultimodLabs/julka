use std::path::{Path, PathBuf};

use super::{
    BranchPlace, NewWorktree, RemoteBranches, Worktree, WorktreeError, WorktreeManager,
    branch_place, default_base, ticket_branch, worktree_path,
};

const ORIGIN: &str = "origin";
const TICKET_PREFIX: &str = "fix";

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketPlan {
    pub base: Option<String>,
    pub branch: String,
}

pub fn plan_ticket_worktree(project: &Path, number: u32, title: &str) -> TicketPlan {
    TicketPlan {
        base: default_base(project),
        branch: ticket_branch(TICKET_PREFIX, number, title),
    }
}

pub async fn open_ticket_worktree<G>(
    git: &G,
    project: &Path,
    worktrees: &[Worktree],
    base: &str,
    branch: &str,
) -> Result<Worktree, WorktreeError>
where
    G: RemoteBranches + WorktreeManager + Sync,
{
    if let Some(checked_out) = worktrees
        .iter()
        .find(|worktree| worktree.branch.as_deref() == Some(branch))
    {
        return Ok(checked_out.clone());
    }
    let path = worktree_path(project, branch);
    match branch_place(project, branch) {
        Some(BranchPlace::Local) => git.check_out(project, &path, branch).await,
        Some(BranchPlace::Origin) => create_from(git, project, path, branch, branch).await,
        None => create_from(git, project, path, branch, base).await,
    }
}

async fn create_from<G>(
    git: &G,
    project: &Path,
    path: PathBuf,
    branch: &str,
    origin_branch: &str,
) -> Result<Worktree, WorktreeError>
where
    G: RemoteBranches + WorktreeManager + Sync,
{
    git.fetch(project, ORIGIN, origin_branch).await?;
    let worktree = NewWorktree {
        path,
        branch: branch.to_string(),
        base: format!("{ORIGIN}/{origin_branch}"),
    };
    git.create(project, &worktree).await
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::projects::GitWorktreeManager;
    use crate::testing::git;

    fn head_of(repository: &Path, reference: &str) -> String {
        let output = std::process::Command::new("git")
            .args(["-C", repository.to_str().unwrap(), "rev-parse", reference])
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn clone_of_a_remote() -> (TempDir, PathBuf, PathBuf) {
        let root = TempDir::new().unwrap();
        let base = root.path().canonicalize().unwrap();
        let upstream = base.join("upstream");
        std::fs::create_dir(&upstream).unwrap();
        git(&upstream, &["init", "-q", "-b", "main"]);
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "start"]);
        git(&base, &["clone", "-q", upstream.to_str().unwrap(), "shop"]);
        (root, upstream, base.join("shop"))
    }

    #[tokio::test]
    async fn opens_the_ticket_worktree_on_the_latest_base() {
        let (_root, upstream, project) = clone_of_a_remote();
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "later"]);

        let worktree = open_ticket_worktree(
            &GitWorktreeManager::default(),
            &project,
            &[],
            "main",
            "fix/#58846-credit-memo",
        )
        .await
        .unwrap();

        assert_eq!(
            (worktree.path.clone(), worktree.branch),
            (
                project
                    .parent()
                    .unwrap()
                    .join("worktrees/shop/fix-58846-credit-memo"),
                Some("fix/#58846-credit-memo".to_string())
            )
        );
        assert_eq!(head_of(&worktree.path, "HEAD"), head_of(&upstream, "main"));
    }

    #[tokio::test]
    async fn a_base_that_cannot_be_fetched_opens_nothing() {
        let (_root, _upstream, project) = clone_of_a_remote();

        let worktree = open_ticket_worktree(
            &GitWorktreeManager::default(),
            &project,
            &[],
            "release",
            "fix/#1-x",
        )
        .await;

        assert!(
            matches!(worktree, Err(WorktreeError::Refused(_))),
            "{worktree:?}"
        );
        assert!(!project.parent().unwrap().join("worktrees").exists());
    }

    #[tokio::test]
    async fn a_ticket_already_checked_out_is_opened_where_it_is() {
        let (_root, _upstream, project) = clone_of_a_remote();
        let checked_out = Worktree {
            path: project.with_file_name("elsewhere"),
            branch: Some("fix/#1-x".into()),
            main: false,
        };

        let worktree = open_ticket_worktree(
            &GitWorktreeManager::with_git("julka-no-such-git"),
            &project,
            std::slice::from_ref(&checked_out),
            "main",
            "fix/#1-x",
        )
        .await;

        assert_eq!(worktree, Ok(checked_out));
    }

    #[tokio::test]
    async fn a_ticket_branch_left_without_a_checkout_keeps_its_work() {
        let (_root, _upstream, project) = clone_of_a_remote();
        git(&project, &["switch", "-q", "-c", "fix/#1-x"]);
        git(&project, &["commit", "-q", "--allow-empty", "-m", "work"]);
        git(&project, &["switch", "-q", "main"]);

        let worktree = open_ticket_worktree(
            &GitWorktreeManager::default(),
            &project,
            &[],
            "main",
            "fix/#1-x",
        )
        .await
        .unwrap();

        assert_eq!(
            head_of(&worktree.path, "HEAD"),
            head_of(&project, "fix/#1-x")
        );
    }

    #[tokio::test]
    async fn a_ticket_branch_known_only_from_origin_continues_from_origin() {
        let (_root, upstream, project) = clone_of_a_remote();
        git(&upstream, &["switch", "-q", "-c", "fix/#1-x"]);
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "work"]);
        git(&project, &["fetch", "-q"]);
        git(
            &upstream,
            &["commit", "-q", "--allow-empty", "-m", "more work"],
        );

        let worktree = open_ticket_worktree(
            &GitWorktreeManager::default(),
            &project,
            &[],
            "main",
            "fix/#1-x",
        )
        .await
        .unwrap();

        assert_eq!(
            (worktree.branch.clone(), head_of(&worktree.path, "HEAD")),
            (Some("fix/#1-x".into()), head_of(&upstream, "fix/#1-x"))
        );
    }

    #[test]
    fn a_ticket_worktree_is_planned_from_the_default_base() {
        let (_root, _upstream, project) = clone_of_a_remote();

        assert_eq!(
            plan_ticket_worktree(&project, 58846, "Validate credit memo amount"),
            TicketPlan {
                base: Some("main".into()),
                branch: "fix/#58846-validate-credit-memo-amount".into(),
            }
        );
    }
}
