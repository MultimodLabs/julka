use std::path::Path;

use super::ForgeAddress;

const ORIGIN: &str = "origin";

pub trait ForgeLocator {
    fn locate(&self, project: &Path) -> Option<ForgeAddress>;
}

#[derive(Clone)]
pub struct GitOrigin;

impl ForgeLocator for GitOrigin {
    fn locate(&self, project: &Path) -> Option<ForgeAddress> {
        let repository = gix::discover(project).ok()?;
        let origin = repository.find_remote(ORIGIN).ok()?;
        let url = origin.url(gix::remote::Direction::Fetch)?;
        ForgeAddress::from_url(url)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::testing::git;

    const SYLIUS: &str = "https://github.com/Sylius/Sylius.git";

    fn repository() -> TempDir {
        let folder = TempDir::new().unwrap();
        git(folder.path(), &["init", "-q"]);
        folder
    }

    #[test]
    fn a_project_is_located_on_the_forge_of_its_origin() {
        let project = repository();
        git(project.path(), &["remote", "add", "origin", SYLIUS]);

        assert_eq!(
            GitOrigin.locate(project.path()),
            ForgeAddress::from_remote(SYLIUS)
        );
    }

    #[test]
    fn a_project_without_origin_has_no_forge() {
        let project = repository();
        git(project.path(), &["remote", "add", "fork", SYLIUS]);

        assert_eq!(GitOrigin.locate(project.path()), None);
    }

    #[test]
    fn a_folder_outside_git_has_no_forge() {
        let folder = TempDir::new().unwrap();

        assert_eq!(GitOrigin.locate(folder.path()), None);
    }

    #[test]
    fn the_origin_is_read_after_git_rewrites_it() {
        let project = repository();
        git(
            project.path(),
            &["config", "url.https://github.com/.insteadOf", "gh:"],
        );
        git(
            project.path(),
            &["remote", "add", "origin", "gh:Sylius/Sylius"],
        );

        assert_eq!(
            GitOrigin.locate(project.path()),
            ForgeAddress::from_remote(SYLIUS)
        );
    }

    #[test]
    fn a_folder_inside_a_project_is_located_on_its_forge() {
        let project = repository();
        git(project.path(), &["remote", "add", "origin", SYLIUS]);
        let folder = project.path().join("src");
        std::fs::create_dir(&folder).unwrap();

        assert_eq!(GitOrigin.locate(&folder), ForgeAddress::from_remote(SYLIUS));
    }
}
