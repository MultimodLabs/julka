use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use tokio::process::Command;

use super::Worktree;

const END_OF_OPTIONS: &str = "--end-of-options";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWorktree {
    pub path: PathBuf,
    pub branch: String,
    pub base: String,
}

pub trait RemoteBranches {
    fn fetch(
        &self,
        project: &Path,
        remote: &str,
        branch: &str,
    ) -> impl Future<Output = Result<(), WorktreeError>> + Send;
}

pub trait WorktreeManager {
    fn create(
        &self,
        project: &Path,
        worktree: &NewWorktree,
    ) -> impl Future<Output = Result<Worktree, WorktreeError>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeError {
    GitMissing(String),
    Refused(String),
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GitMissing(reason) => write!(formatter, "git could not run: {reason}"),
            Self::Refused(reason) => write!(formatter, "git refused: {reason}"),
        }
    }
}

impl std::error::Error for WorktreeError {}

pub struct GitWorktreeManager {
    git: String,
}

impl Default for GitWorktreeManager {
    fn default() -> Self {
        Self::with_git("git")
    }
}

impl GitWorktreeManager {
    pub fn with_git(git: &str) -> Self {
        Self {
            git: git.to_string(),
        }
    }

    async fn run(&self, project: &Path, args: &[&OsStr]) -> Result<(), WorktreeError> {
        let mut command = Command::new(&self.git);
        command.arg("-C").arg(project).args(args).kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let output = command
            .output()
            .await
            .map_err(|error| WorktreeError::GitMissing(error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            let complaint = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(WorktreeError::Refused(complaint))
        }
    }
}

impl RemoteBranches for GitWorktreeManager {
    async fn fetch(&self, project: &Path, remote: &str, branch: &str) -> Result<(), WorktreeError> {
        let args = [
            OsStr::new("fetch"),
            OsStr::new(END_OF_OPTIONS),
            OsStr::new(remote),
            OsStr::new(branch),
        ];
        self.run(project, &args).await
    }
}

impl WorktreeManager for GitWorktreeManager {
    async fn create(
        &self,
        project: &Path,
        worktree: &NewWorktree,
    ) -> Result<Worktree, WorktreeError> {
        let args = [
            OsStr::new("worktree"),
            OsStr::new("add"),
            OsStr::new("-b"),
            OsStr::new(&worktree.branch),
            OsStr::new(END_OF_OPTIONS),
            worktree.path.as_os_str(),
            OsStr::new(&worktree.base),
        ];
        self.run(project, &args).await?;
        Ok(Worktree {
            path: worktree.path.clone(),
            branch: Some(worktree.branch.clone()),
            main: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::testing::git;

    fn repository() -> (TempDir, PathBuf) {
        let root = TempDir::new().unwrap();
        let main = root.path().canonicalize().unwrap().join("shop");
        std::fs::create_dir(&main).unwrap();
        git(&main, &["init", "-q", "-b", "main"]);
        git(&main, &["commit", "-q", "--allow-empty", "-m", "start"]);
        (root, main)
    }

    fn new_worktree(main: &Path, branch: &str, base: &str) -> NewWorktree {
        NewWorktree {
            path: main.parent().unwrap().join("worktrees").join("shop-58846"),
            branch: branch.to_string(),
            base: base.to_string(),
        }
    }

    #[tokio::test]
    async fn creates_a_worktree_on_a_new_branch_from_the_base() {
        let (_root, main) = repository();
        let wanted = new_worktree(&main, "fix/#58846-credit-memo", "main");

        let created = GitWorktreeManager::default().create(&main, &wanted).await;

        assert_eq!(
            created,
            Ok(Worktree {
                path: wanted.path.clone(),
                branch: Some("fix/#58846-credit-memo".into()),
                main: false,
            })
        );
        assert!(wanted.path.join(".git").exists());
    }

    #[tokio::test]
    async fn a_branch_that_already_exists_is_refused() {
        let (_root, main) = repository();
        git(&main, &["branch", "fix/#58846-credit-memo"]);

        let created = GitWorktreeManager::default()
            .create(
                &main,
                &new_worktree(&main, "fix/#58846-credit-memo", "main"),
            )
            .await;

        assert!(
            matches!(created, Err(WorktreeError::Refused(_))),
            "{created:?}"
        );
    }

    #[tokio::test]
    async fn an_unknown_base_is_refused() {
        let (_root, main) = repository();

        let created = GitWorktreeManager::default()
            .create(&main, &new_worktree(&main, "fix/#1-x", "release"))
            .await;

        assert!(
            matches!(created, Err(WorktreeError::Refused(_))),
            "{created:?}"
        );
    }

    #[tokio::test]
    async fn without_git_nothing_is_created() {
        let (_root, main) = repository();

        let created = GitWorktreeManager::with_git("julka-no-such-git")
            .create(&main, &new_worktree(&main, "fix/#1-x", "main"))
            .await;

        assert!(
            matches!(created, Err(WorktreeError::GitMissing(_))),
            "{created:?}"
        );
    }

    #[test]
    fn worktree_errors_explain_themselves() {
        let messages = [
            WorktreeError::GitMissing("No such file or directory".into()),
            WorktreeError::Refused("invalid reference: release".into()),
        ]
        .map(|error| error.to_string());

        assert_eq!(
            messages,
            [
                "git could not run: No such file or directory",
                "git refused: invalid reference: release",
            ]
        );
    }

    fn clone_of_a_remote() -> (TempDir, PathBuf, PathBuf) {
        let (root, upstream) = repository();
        let project = root.path().canonicalize().unwrap().join("clone");
        git(
            root.path(),
            &["clone", "-q", upstream.to_str().unwrap(), "clone"],
        );
        (root, upstream, project)
    }

    fn head_of(repository: &Path, reference: &str) -> String {
        let output = std::process::Command::new("git")
            .args(["-C", repository.to_str().unwrap(), "rev-parse", reference])
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    #[tokio::test]
    async fn fetching_brings_the_latest_commit_of_the_base() {
        let (_root, upstream, project) = clone_of_a_remote();
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "later"]);

        GitWorktreeManager::default()
            .fetch(&project, "origin", "main")
            .await
            .unwrap();

        assert_eq!(head_of(&project, "origin/main"), head_of(&upstream, "main"));
    }

    #[tokio::test]
    async fn fetching_an_unknown_branch_is_refused() {
        let (_root, _upstream, project) = clone_of_a_remote();

        let fetched = GitWorktreeManager::default()
            .fetch(&project, "origin", "release")
            .await;

        assert!(
            matches!(fetched, Err(WorktreeError::Refused(_))),
            "{fetched:?}"
        );
    }

    #[tokio::test]
    async fn a_base_that_looks_like_an_option_is_not_one() {
        let (_root, main) = repository();

        let created = GitWorktreeManager::default()
            .create(&main, &new_worktree(&main, "fix/#1-x", "--no-checkout"))
            .await;

        assert!(
            matches!(created, Err(WorktreeError::Refused(_))),
            "{created:?}"
        );
    }

    #[tokio::test]
    async fn a_branch_to_fetch_that_looks_like_an_option_is_not_one() {
        let (_root, _upstream, project) = clone_of_a_remote();

        let fetched = GitWorktreeManager::default()
            .fetch(&project, "origin", "--dry-run")
            .await;

        assert!(
            matches!(fetched, Err(WorktreeError::Refused(_))),
            "{fetched:?}"
        );
    }
}
