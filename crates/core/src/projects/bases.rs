use std::path::Path;

const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
const ORIGIN_BRANCHES: &str = "refs/remotes/origin/";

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
}
