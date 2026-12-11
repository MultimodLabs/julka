const GITHUB_HOST: &str = "github.com";
const GITHUB_HOSTS: [&str; 3] = [GITHUB_HOST, "www.github.com", "ssh.github.com"];
const GITLAB_MARK: &str = "gitlab";

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "lowercase")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeKind {
    GitHub,
    GitLab,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forge {
    pub kind: ForgeKind,
    pub host: String,
}

impl Forge {
    fn serving(host: &str) -> Option<Self> {
        if GITHUB_HOSTS.contains(&host) {
            Some(Self::at(ForgeKind::GitHub, GITHUB_HOST))
        } else if host.contains(GITLAB_MARK) {
            Some(Self::at(ForgeKind::GitLab, host))
        } else {
            None
        }
    }

    fn at(kind: ForgeKind, host: &str) -> Self {
        Self {
            kind,
            host: host.to_string(),
        }
    }
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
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
        let forge = Forge::serving(url.host()?)?;
        let path = project_path(&url.path.to_string())?;
        Some(Self { forge, path })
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

    #[test]
    fn github_s_other_hosts_point_to_github() {
        assert_eq!(
            ForgeAddress::from_remote("ssh://git@ssh.github.com:443/Sylius/Sylius.git"),
            address(ForgeKind::GitHub, "github.com", "Sylius/Sylius")
        );
    }
}
