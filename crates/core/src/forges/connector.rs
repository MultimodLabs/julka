use super::{Forge, ForgeClient, ForgeError, ForgeKind, GitHub, TokenSource};

pub trait ForgeConnector {
    type Client: ForgeClient + Send + Sync;

    fn connect(
        &self,
        forge: &Forge,
    ) -> impl Future<Output = Result<Self::Client, ForgeError>> + Send;
}

pub struct GitHubConnector<T> {
    token: T,
}

impl<T: TokenSource + Sync> GitHubConnector<T> {
    pub fn new(token: T) -> Self {
        Self { token }
    }
}

impl<T: TokenSource + Sync> ForgeConnector for GitHubConnector<T> {
    type Client = GitHub;

    async fn connect(&self, forge: &Forge) -> Result<GitHub, ForgeError> {
        match forge.kind {
            ForgeKind::GitHub => GitHub::new(self.token.token().await?),
            ForgeKind::GitLab => Err(ForgeError::Unsupported(forge.host.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Token(Result<String, ForgeError>);

    impl TokenSource for Token {
        async fn token(&self) -> Result<String, ForgeError> {
            self.0.clone()
        }
    }

    fn forge(kind: ForgeKind, host: &str) -> Forge {
        Forge {
            kind,
            host: host.to_string(),
        }
    }

    #[tokio::test]
    async fn connects_to_github_with_the_token() {
        let connector = GitHubConnector::new(Token(Ok("a-token".into())));

        let client = connector
            .connect(&forge(ForgeKind::GitHub, "github.com"))
            .await;

        assert!(client.is_ok());
    }

    #[tokio::test]
    async fn without_a_token_github_cannot_be_reached() {
        let connector =
            GitHubConnector::new(Token(Err(ForgeError::NoToken("gh: not logged in".into()))));

        let client = connector
            .connect(&forge(ForgeKind::GitHub, "github.com"))
            .await;

        assert_eq!(
            client.err(),
            Some(ForgeError::NoToken("gh: not logged in".into()))
        );
    }

    #[tokio::test]
    async fn gitlab_is_not_supported_yet() {
        let connector = GitHubConnector::new(Token(Ok("a-token".into())));

        let client = connector
            .connect(&forge(ForgeKind::GitLab, "gitlab.acseo.co"))
            .await;

        assert_eq!(
            client.err(),
            Some(ForgeError::Unsupported("gitlab.acseo.co".into()))
        );
    }
}
