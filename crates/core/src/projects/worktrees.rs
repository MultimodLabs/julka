use std::path::{Path, PathBuf};

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub main: bool,
}

pub trait WorktreeSource {
    fn worktrees(&self, project: &Path) -> Vec<Worktree>;
}

pub struct GitWorktrees;

impl WorktreeSource for GitWorktrees {
    fn worktrees(&self, project: &Path) -> Vec<Worktree> {
        gix::open(project)
            .ok()
            .and_then(|repository| checkouts(&repository))
            .unwrap_or_else(|| {
                vec![Worktree {
                    path: native(project),
                    branch: None,
                    main: true,
                }]
            })
    }
}

fn checkouts(repository: &gix::Repository) -> Option<Vec<Worktree>> {
    let main = repository.main_repo().ok()?;
    let main_path = main.workdir().map(native);
    let listed = repository.worktrees_including_main().ok()?;
    Some(
        listed
            .filter_map(Result::ok)
            .filter_map(|checkout| worktree(&checkout, main_path.as_deref()))
            .collect(),
    )
}

fn worktree(checkout: &gix::Repository, main_path: Option<&Path>) -> Option<Worktree> {
    let path = checkout
        .workdir()
        .filter(|path| path.exists())
        .map(native)?;
    let branch = checkout.head_name().ok().flatten();
    Some(Worktree {
        main: Some(path.as_path()) == main_path,
        branch: branch.map(|name| name.shorten().to_string()),
        path,
    })
}

fn native(path: &Path) -> PathBuf {
    dunce::simplified(path).components().collect()
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let inherited_git_settings = std::env::vars_os()
            .map(|(name, _)| name)
            .filter(|name| name.to_string_lossy().starts_with("GIT_"));
        let mut command = Command::new("git");
        for name in inherited_git_settings {
            command.env_remove(name);
        }
        let status = command
            .args([
                "-c",
                "user.name=Julka",
                "-c",
                "user.email=julka@example.com",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(status.status.success(), "{status:?}");
    }

    fn repository() -> (TempDir, PathBuf) {
        let root = TempDir::new().unwrap();
        let main = dunce::canonicalize(root.path()).unwrap().join("shop");
        std::fs::create_dir(&main).unwrap();
        git(&main, &["init", "-q", "-b", "release"]);
        git(&main, &["commit", "-q", "--allow-empty", "-m", "start"]);
        (root, main)
    }

    fn main_worktree(path: &Path, branch: &str) -> Worktree {
        Worktree {
            path: path.to_path_buf(),
            branch: Some(branch.into()),
            main: true,
        }
    }

    #[test]
    fn a_folder_outside_git_is_its_only_worktree() {
        let folder = TempDir::new().unwrap();
        let path = dunce::canonicalize(folder.path()).unwrap();

        assert_eq!(
            GitWorktrees.worktrees(&path),
            [Worktree {
                path: path.clone(),
                branch: None,
                main: true,
            }]
        );
    }

    #[test]
    fn a_folder_outside_git_given_by_its_verbatim_windows_path_is_listed_by_its_plain_path() {
        let folder = TempDir::new().unwrap();
        let path = dunce::canonicalize(folder.path()).unwrap();

        assert_eq!(
            GitWorktrees.worktrees(&path.canonicalize().unwrap()),
            [Worktree {
                path,
                branch: None,
                main: true,
            }]
        );
    }

    #[test]
    fn a_repository_without_worktrees_is_its_main_checkout() {
        let (_root, main) = repository();

        assert_eq!(
            GitWorktrees.worktrees(&main),
            [main_worktree(&main, "release")]
        );
    }

    #[test]
    fn the_linked_worktrees_follow_the_main_checkout_with_their_branch() {
        let (_root, main) = repository();
        git(
            &main,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "fix/checkout",
                "worktrees/56064",
            ],
        );
        git(
            &main,
            &["worktree", "add", "-q", "--detach", "../shop-review"],
        );

        let mut listed = GitWorktrees.worktrees(&main);
        listed[1..].sort_by(|a, b| a.path.cmp(&b.path));

        assert_eq!(
            listed,
            [
                main_worktree(&main, "release"),
                Worktree {
                    path: main.join("worktrees/56064"),
                    branch: Some("fix/checkout".into()),
                    main: false,
                },
                Worktree {
                    path: main.parent().unwrap().join("shop-review"),
                    branch: None,
                    main: false,
                },
            ]
        );
    }

    #[test]
    fn a_repository_given_by_its_verbatim_windows_path_is_listed_by_plain_paths() {
        let (_root, main) = repository();
        git(
            &main,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "fix/checkout",
                "worktrees/56064",
            ],
        );

        assert_eq!(
            GitWorktrees.worktrees(&main.canonicalize().unwrap()),
            [
                main_worktree(&main, "release"),
                Worktree {
                    path: main.join("worktrees/56064"),
                    branch: Some("fix/checkout".into()),
                    main: false,
                },
            ]
        );
    }

    #[test]
    fn the_worktrees_of_a_bare_repository_are_listed_without_it() {
        let (root, main) = repository();
        let parent = main.parent().unwrap().to_path_buf();
        git(&parent, &["clone", "-q", "--bare", "shop", "shop.git"]);
        git(
            &parent.join("shop.git"),
            &["worktree", "add", "-q", "-b", "feature", "../feature"],
        );
        let feature = parent.join("feature");

        assert_eq!(
            GitWorktrees.worktrees(&feature),
            [Worktree {
                path: feature.clone(),
                branch: Some("feature".into()),
                main: false,
            }]
        );
        drop(root);
    }

    #[test]
    fn a_worktree_whose_folder_was_deleted_is_left_out() {
        let (_root, main) = repository();
        git(
            &main,
            &["worktree", "add", "-q", "-b", "gone", "worktrees/gone"],
        );
        std::fs::remove_dir_all(main.join("worktrees/gone")).unwrap();

        assert_eq!(
            GitWorktrees.worktrees(&main),
            [main_worktree(&main, "release")]
        );
    }
}
