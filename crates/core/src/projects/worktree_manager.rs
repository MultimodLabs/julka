use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

use super::Worktree;
use crate::process::run_to_end;

const END_OF_OPTIONS: &str = "--end-of-options";
const HINT: &str = "hint:";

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

    fn check_out(
        &self,
        project: &Path,
        path: &Path,
        branch: &str,
    ) -> impl Future<Output = Result<Worktree, WorktreeError>> + Send;

    fn remove(
        &self,
        project: &Path,
        path: &Path,
    ) -> impl Future<Output = Result<(), WorktreeError>> + Send;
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
        let output = run_to_end(&self.git, args, project, &[("GIT_TERMINAL_PROMPT", "0")])
            .await
            .map_err(|error| WorktreeError::GitMissing(error.to_string()))?;
        if output.success {
            Ok(())
        } else {
            Err(WorktreeError::Refused(reason(&output.stderr)))
        }
    }
}

impl RemoteBranches for GitWorktreeManager {
    async fn fetch(&self, project: &Path, remote: &str, branch: &str) -> Result<(), WorktreeError> {
        let refspec = format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}");
        let args = [
            OsStr::new("fetch"),
            OsStr::new(END_OF_OPTIONS),
            OsStr::new(remote),
            OsStr::new(&refspec),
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
            OsStr::new("--no-track"),
            OsStr::new("-b"),
            OsStr::new(&worktree.branch),
            OsStr::new(END_OF_OPTIONS),
            worktree.path.as_os_str(),
            OsStr::new(&worktree.base),
        ];
        self.run(project, &args).await?;
        Ok(added(&worktree.path, &worktree.branch))
    }

    async fn check_out(
        &self,
        project: &Path,
        path: &Path,
        branch: &str,
    ) -> Result<Worktree, WorktreeError> {
        let args = [
            OsStr::new("worktree"),
            OsStr::new("add"),
            OsStr::new(END_OF_OPTIONS),
            path.as_os_str(),
            OsStr::new(branch),
        ];
        self.run(project, &args).await?;
        Ok(added(path, branch))
    }

    async fn remove(&self, project: &Path, path: &Path) -> Result<(), WorktreeError> {
        let args = [
            OsStr::new("worktree"),
            OsStr::new("remove"),
            OsStr::new(END_OF_OPTIONS),
            path.as_os_str(),
        ];
        self.run(project, &args).await
    }
}

fn added(path: &Path, branch: &str) -> Worktree {
    Worktree {
        path: dunce::canonicalize(path).unwrap_or(path.to_path_buf()),
        branch: Some(branch.to_string()),
        main: false,
    }
}

fn reason(complaint: &str) -> String {
    complaint
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(HINT))
        .collect::<Vec<_>>()
        .join("\n")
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
    async fn a_refusal_gives_only_git_s_reason() {
        let (_root, main) = repository();
        git(&main, &["branch", "fix/#58846-credit-memo"]);

        let created = GitWorktreeManager::default()
            .create(
                &main,
                &new_worktree(&main, "fix/#58846-credit-memo", "main"),
            )
            .await;

        assert!(
            matches!(&created, Err(WorktreeError::Refused(reason)) if reason.contains("fix/#58846-credit-memo") && !reason.contains("hint:")),
            "{created:?}"
        );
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
    async fn checks_out_a_branch_that_already_exists() {
        let (_root, main) = repository();
        git(&main, &["branch", "fix/#58846-credit-memo"]);
        let path = main.parent().unwrap().join("worktrees").join("shop-58846");

        let checked_out = GitWorktreeManager::default()
            .check_out(&main, &path, "fix/#58846-credit-memo")
            .await;

        assert_eq!(
            checked_out,
            Ok(Worktree {
                path: path.clone(),
                branch: Some("fix/#58846-credit-memo".into()),
                main: false,
            })
        );
        assert!(path.join(".git").exists());
    }

    #[tokio::test]
    async fn checking_out_a_branch_that_does_not_exist_is_refused() {
        let (_root, main) = repository();
        let path = main.parent().unwrap().join("worktrees").join("shop-1");

        let checked_out = GitWorktreeManager::default()
            .check_out(&main, &path, "fix/#1-x")
            .await;

        assert!(
            matches!(checked_out, Err(WorktreeError::Refused(_))),
            "{checked_out:?}"
        );
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn a_branch_to_check_out_that_looks_like_an_option_is_not_one() {
        let (_root, main) = repository();
        let path = main.parent().unwrap().join("worktrees").join("shop-1");

        let checked_out = GitWorktreeManager::default()
            .check_out(&main, &path, "--detach")
            .await;

        assert!(
            matches!(checked_out, Err(WorktreeError::Refused(_))),
            "{checked_out:?}"
        );
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn removes_a_worktree_and_keeps_its_branch() {
        let (_root, main) = repository();
        let manager = GitWorktreeManager::default();
        let wanted = new_worktree(&main, "fix/#1-x", "main");
        manager.create(&main, &wanted).await.unwrap();

        let removed = manager.remove(&main, &wanted.path).await;

        assert_eq!(removed, Ok(()));
        assert!(!wanted.path.exists());
        git(&main, &["rev-parse", "--verify", "-q", "fix/#1-x"]);
    }

    #[tokio::test]
    async fn a_worktree_with_uncommitted_work_is_kept() {
        let (_root, main) = repository();
        let manager = GitWorktreeManager::default();
        let wanted = new_worktree(&main, "fix/#1-x", "main");
        manager.create(&main, &wanted).await.unwrap();
        std::fs::write(wanted.path.join("draft.txt"), "work").unwrap();

        let removed = manager.remove(&main, &wanted.path).await;

        assert!(
            matches!(&removed, Err(WorktreeError::Refused(reason)) if reason.contains("draft.txt") || reason.contains("untracked")),
            "{removed:?}"
        );
        assert!(wanted.path.join("draft.txt").exists());
    }

    #[tokio::test]
    async fn a_worktree_to_remove_that_looks_like_an_option_is_not_one() {
        let (_root, main) = repository();

        let removed = GitWorktreeManager::default()
            .remove(&main, Path::new("--force"))
            .await;

        assert!(
            matches!(removed, Err(WorktreeError::Refused(_))),
            "{removed:?}"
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

    #[cfg(unix)]
    #[tokio::test]
    async fn git_never_waits_for_a_password_typed_in_a_terminal() {
        use std::os::unix::fs::PermissionsExt;
        let folder = TempDir::new().unwrap();
        let fake_git = folder.path().join("git");
        std::fs::write(
            &fake_git,
            "#!/bin/sh\necho \"prompt: $GIT_TERMINAL_PROMPT\" >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake_git, std::fs::Permissions::from_mode(0o755)).unwrap();

        let fetched = GitWorktreeManager::with_git(fake_git.to_str().unwrap())
            .fetch(folder.path(), "origin", "main")
            .await;

        assert_eq!(fetched, Err(WorktreeError::Refused("prompt: 0".into())));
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

    #[cfg(unix)]
    #[tokio::test]
    async fn a_worktree_is_given_by_the_path_git_records() {
        use crate::projects::{GitWorktrees, WorktreeSource};

        let (root, main) = repository();
        let linked = root.path().join("linked");
        std::os::unix::fs::symlink(&main, &linked).unwrap();
        let wanted = NewWorktree {
            path: linked.join("worktrees").join("fix-1-x"),
            branch: "fix/#1-x".into(),
            base: "main".into(),
        };

        let created = GitWorktreeManager::default()
            .create(&linked, &wanted)
            .await
            .unwrap();

        assert!(
            GitWorktrees.worktrees(&main).contains(&created),
            "{created:?}"
        );
    }

    #[tokio::test]
    async fn a_new_branch_does_not_track_its_base() {
        let (_root, _upstream, project) = clone_of_a_remote();
        let wanted = new_worktree(&project, "fix/#1-x", "origin/main");

        GitWorktreeManager::default()
            .create(&project, &wanted)
            .await
            .unwrap();

        let upstream = std::process::Command::new("git")
            .args([
                "-C",
                project.to_str().unwrap(),
                "rev-parse",
                "--abbrev-ref",
                "fix/#1-x@{upstream}",
            ])
            .output()
            .unwrap();
        assert!(!upstream.status.success(), "{upstream:?}");
    }

    #[tokio::test]
    async fn fetching_updates_a_base_outside_the_cloned_branches() {
        let (root, upstream) = repository();
        git(&upstream, &["branch", "develop"]);
        git(
            root.path(),
            &[
                "clone",
                "-q",
                "--single-branch",
                upstream.to_str().unwrap(),
                "narrow",
            ],
        );
        let project = root.path().canonicalize().unwrap().join("narrow");

        GitWorktreeManager::default()
            .fetch(&project, "origin", "develop")
            .await
            .unwrap();

        assert_eq!(
            head_of(&project, "origin/develop"),
            head_of(&upstream, "develop")
        );
    }
}
