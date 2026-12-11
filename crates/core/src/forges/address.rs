const GITHUB_HOST: &str = "github.com";
const GITLAB_MARK: &str = "gitlab";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeKind {
    GitHub,
    GitLab,
}

impl ForgeKind {
    fn serving(host: &str) -> Option<Self> {
        if host == GITHUB_HOST {
            Some(Self::GitHub)
        } else if host.contains(GITLAB_MARK) {
            Some(Self::GitLab)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forge {
    pub kind: ForgeKind,
    pub host: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeAddress {
    pub forge: Forge,
    pub path: String,
}

impl ForgeAddress {
    pub fn from_remote(url: &str) -> Option<Self> {
        Self::from_url(&gix::url::parse(url).ok()?)
    }

    pub(super) fn from_url(url: &gix::Url) -> Option<Self> {
        let host = url.host()?;
        let path = project_path(&url.path.to_string())?;
        Some(Self {
            forge: Forge {
                kind: ForgeKind::serving(host)?,
                host: host.to_string(),
            },
            path,
        })
    }
}

fn project_path(path: &str) -> Option<String> {
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (!path.is_empty()).then(|| path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(kind: ForgeKind, host: &str, path: &str) -> Option<ForgeAddress> {
        Some(ForgeAddress {
            forge: Forge {
                kind,
                host: host.to_string(),
            },
            path: path.to_string(),
        })
    }

    #[test]
    fn a_github_https_remote_points_to_github() {
        assert_eq!(
            ForgeAddress::from_remote("https://github.com/Sylius/Sylius"),
            address(ForgeKind::GitHub, "github.com", "Sylius/Sylius")
        );
    }

    #[test]
    fn a_host_named_after_gitlab_is_a_gitlab_instance() {
        assert_eq!(
            ForgeAddress::from_remote("https://gitlab.acseo.co/acseoteam/shop/ekoi"),
            address(ForgeKind::GitLab, "gitlab.acseo.co", "acseoteam/shop/ekoi")
        );
    }

    #[test]
    fn an_ssh_remote_drops_its_git_suffix() {
        assert_eq!(
            ForgeAddress::from_remote("git@github.com:Sylius/Sylius.git"),
            address(ForgeKind::GitHub, "github.com", "Sylius/Sylius")
        );
    }

    #[test]
    fn a_remote_without_a_project_path_has_no_address() {
        assert_eq!(ForgeAddress::from_remote("https://github.com/"), None);
    }

    #[test]
    fn a_trailing_slash_is_not_part_of_the_path() {
        assert_eq!(
            ForgeAddress::from_remote("https://github.com/Sylius/Sylius/"),
            address(ForgeKind::GitHub, "github.com", "Sylius/Sylius")
        );
    }

    #[test]
    fn a_local_remote_has_no_forge() {
        assert_eq!(ForgeAddress::from_remote("/srv/git/shop.git"), None);
    }

    #[test]
    fn gitlab_com_is_a_gitlab_instance() {
        assert_eq!(
            ForgeAddress::from_remote("https://gitlab.com/inkscape/inkscape"),
            address(ForgeKind::GitLab, "gitlab.com", "inkscape/inkscape")
        );
    }

    #[test]
    fn an_unknown_host_has_no_forge() {
        assert_eq!(
            ForgeAddress::from_remote("git@bitbucket.org:team/shop.git"),
            None
        );
    }

    #[test]
    fn the_host_is_compared_without_case() {
        assert_eq!(
            ForgeAddress::from_remote("https://GitHub.com/Sylius/Sylius"),
            address(ForgeKind::GitHub, "github.com", "Sylius/Sylius")
        );
    }
}
