use std::path::Path;

const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
const ORIGIN_BRANCHES: &str = "refs/remotes/origin/";
const LOCAL_BRANCHES: &str = "refs/heads/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchPlace {
    Local,
    Origin,
}

pub fn branch_place(project: &Path, branch: &str) -> Option<BranchPlace> {
    let repository = gix::discover(project).ok()?;
    let has = |prefix: &str| {
        repository
            .find_reference(format!("{prefix}{branch}").as_str())
            .is_ok()
    };
    if has(LOCAL_BRANCHES) {
        Some(BranchPlace::Local)
    } else {
        has(ORIGIN_BRANCHES).then_some(BranchPlace::Origin)
    }
}

pub fn default_base(project: &Path) -> Option<String> {
    let repository = gix::discover(project).ok()?;
    let head = repository.find_reference(ORIGIN_HEAD).ok()?;
    let target = head.target().try_name()?.as_bstr().to_string();
    target
        .strip_prefix(ORIGIN_BRANCHES)
        .map(ToString::to_string)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::testing::git;

    fn upstream(root: &Path, branch: &str) -> std::path::PathBuf {
        let upstream = root.join("upstream");
        std::fs::create_dir(&upstream).unwrap();
        git(&upstream, &["init", "-q", "-b", branch]);
        git(&upstream, &["commit", "-q", "--allow-empty", "-m", "start"]);
        upstream
    }

    #[test]
    fn the_default_base_is_the_branch_origin_points_to() {
        let root = TempDir::new().unwrap();
        let upstream = upstream(root.path(), "develop");
        git(
            root.path(),
            &["clone", "-q", upstream.to_str().unwrap(), "clone"],
        );

        assert_eq!(
            default_base(&root.path().join("clone")),
            Some("develop".into())
        );
    }

    #[test]
    fn a_repository_without_origin_has_no_default_base() {
        let root = TempDir::new().unwrap();
        let alone = upstream(root.path(), "main");

        assert_eq!(default_base(&alone), None);
    }

    fn clone_of(root: &Path) -> std::path::PathBuf {
        let upstream = upstream(root, "main");
        git(&upstream, &["branch", "fix/#2-shared"]);
        git(root, &["clone", "-q", upstream.to_str().unwrap(), "clone"]);
        root.join("clone")
    }

    #[test]
    fn a_branch_of_the_clone_is_local() {
        let root = TempDir::new().unwrap();
        let clone = clone_of(root.path());
        git(&clone, &["branch", "fix/#1-mine"]);

        assert_eq!(
            branch_place(&clone, "fix/#1-mine"),
            Some(BranchPlace::Local)
        );
    }

    #[test]
    fn a_branch_known_only_from_origin_is_on_origin() {
        let root = TempDir::new().unwrap();
        let clone = clone_of(root.path());

        assert_eq!(
            branch_place(&clone, "fix/#2-shared"),
            Some(BranchPlace::Origin)
        );
    }

    #[test]
    fn a_branch_both_local_and_on_origin_is_local() {
        let root = TempDir::new().unwrap();
        let clone = clone_of(root.path());
        git(&clone, &["branch", "fix/#2-shared", "origin/fix/#2-shared"]);

        assert_eq!(
            branch_place(&clone, "fix/#2-shared"),
            Some(BranchPlace::Local)
        );
    }

    #[test]
    fn a_branch_nobody_has_is_nowhere() {
        let root = TempDir::new().unwrap();
        let clone = clone_of(root.path());

        assert_eq!(branch_place(&clone, "fix/#3-gone"), None);
    }

    #[test]
    fn a_folder_without_git_has_no_branch() {
        let root = TempDir::new().unwrap();

        assert_eq!(branch_place(root.path(), "main"), None);
    }
}
