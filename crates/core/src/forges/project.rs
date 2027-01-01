use std::path::Path;

use super::{
    ForgeAddress, ForgeClient, ForgeConnector, ForgeError, ForgeLocator, PullRequest, Ticket,
};

pub struct ProjectForge<L, C> {
    locator: L,
    connector: C,
}

impl<L, C> ProjectForge<L, C>
where
    L: ForgeLocator + Clone + Send + Sync + 'static,
    C: ForgeConnector + Sync,
{
    pub fn new(locator: L, connector: C) -> Self {
        Self { locator, connector }
    }

    pub async fn tickets(&self, project: &Path) -> Result<Vec<Ticket>, ForgeError> {
        let (client, address) = self.reach(project).await?;
        client.tickets(&address).await
    }

    pub async fn pull_requests(&self, project: &Path) -> Result<Vec<PullRequest>, ForgeError> {
        let (client, address) = self.reach(project).await?;
        client.pull_requests(&address).await
    }

    pub async fn locate(&self, project: &Path) -> Option<ForgeAddress> {
        let locator = self.locator.clone();
        let project = project.to_path_buf();
        let located = tokio::task::spawn_blocking(move || locator.locate(&project)).await;
        located.ok().flatten()
    }

    async fn reach(&self, project: &Path) -> Result<(C::Client, ForgeAddress), ForgeError> {
        let address = self.locate(project).await.ok_or(ForgeError::NoForge)?;
        let client = self.connector.connect(&address.forge).await?;
        Ok((client, address))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::Forge;
    use super::*;

    #[derive(Clone)]
    struct Located(Option<ForgeAddress>);

    impl ForgeLocator for Located {
        fn locate(&self, _project: &Path) -> Option<ForgeAddress> {
            self.0.clone()
        }
    }

    #[derive(Clone)]
    struct Listing {
        tickets: Vec<Ticket>,
        pull_requests: Vec<PullRequest>,
        asked: Option<ForgeAddress>,
    }

    struct Connect(Result<Listing, ForgeError>);

    impl ForgeConnector for Connect {
        type Client = Listing;

        async fn connect(&self, _forge: &Forge) -> Result<Listing, ForgeError> {
            self.0.clone()
        }
    }

    impl ForgeClient for Listing {
        async fn tickets(&self, project: &ForgeAddress) -> Result<Vec<Ticket>, ForgeError> {
            self.answer(project, &self.tickets)
        }

        async fn pull_requests(
            &self,
            project: &ForgeAddress,
        ) -> Result<Vec<PullRequest>, ForgeError> {
            self.answer(project, &self.pull_requests)
        }
    }

    impl Listing {
        fn answer<T: Clone>(
            &self,
            project: &ForgeAddress,
            items: &[T],
        ) -> Result<Vec<T>, ForgeError> {
            assert_eq!(self.asked.as_ref(), Some(project));
            Ok(items.to_vec())
        }
    }

    fn sylius() -> ForgeAddress {
        ForgeAddress::from_remote("https://github.com/Sylius/Sylius").unwrap()
    }

    fn listing() -> Listing {
        Listing {
            tickets: vec![Ticket {
                number: 1,
                title: "Broken cart".into(),
                body: String::new(),
                author: "a".into(),
                opened_at: "2026-12-10T08:00:00Z".into(),
                url: "https://github.com/Sylius/Sylius/issues/1".into(),
            }],
            pull_requests: vec![PullRequest {
                number: 2,
                title: "Fix the cart".into(),
                author: "b".into(),
                opened_at: "2026-12-10T09:00:00Z".into(),
                url: "https://github.com/Sylius/Sylius/pull/2".into(),
                branch: "fix/#1-broken-cart".into(),
            }],
            asked: Some(sylius()),
        }
    }

    fn project() -> PathBuf {
        PathBuf::from("/code/sylius")
    }

    #[tokio::test]
    async fn lists_the_tickets_of_the_project_s_forge() {
        let forge = ProjectForge::new(Located(Some(sylius())), Connect(Ok(listing())));

        assert_eq!(forge.tickets(&project()).await, Ok(listing().tickets));
    }

    #[tokio::test]
    async fn lists_the_pull_requests_of_the_project_s_forge() {
        let forge = ProjectForge::new(Located(Some(sylius())), Connect(Ok(listing())));

        assert_eq!(
            forge.pull_requests(&project()).await,
            Ok(listing().pull_requests)
        );
    }

    #[tokio::test]
    async fn a_project_without_a_forge_has_nothing_to_list() {
        let forge = ProjectForge::new(Located(None), Connect(Ok(listing())));

        assert_eq!(forge.tickets(&project()).await, Err(ForgeError::NoForge));
    }

    #[tokio::test]
    async fn a_forge_that_cannot_be_reached_is_an_error() {
        let unreachable = Connect(Err(ForgeError::Unsupported("gitlab.acseo.co".into())));
        let forge = ProjectForge::new(Located(Some(sylius())), unreachable);

        assert_eq!(
            forge.pull_requests(&project()).await,
            Err(ForgeError::Unsupported("gitlab.acseo.co".into()))
        );
    }

    #[tokio::test]
    async fn locates_the_forge_of_a_project() {
        let forge = ProjectForge::new(Located(Some(sylius())), Connect(Ok(listing())));

        assert_eq!(forge.locate(&project()).await, Some(sylius()));
    }
}
