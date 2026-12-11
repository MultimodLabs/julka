use std::fmt;

use super::{ForgeAddress, PullRequest, Ticket};

pub trait ForgeClient {
    fn tickets(
        &self,
        project: &ForgeAddress,
    ) -> impl Future<Output = Result<Vec<Ticket>, ForgeError>> + Send;

    fn pull_requests(
        &self,
        project: &ForgeAddress,
    ) -> impl Future<Output = Result<Vec<PullRequest>, ForgeError>> + Send;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    NoForge,
    Unsupported(String),
    NoToken(String),
    Failed(String),
}

impl fmt::Display for ForgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoForge => write!(formatter, "this project has no known forge"),
            Self::Unsupported(host) => write!(formatter, "{host} is not supported yet"),
            Self::NoToken(reason) => write!(formatter, "no token for the forge: {reason}"),
            Self::Failed(reason) => write!(formatter, "the forge did not answer: {reason}"),
        }
    }
}

impl std::error::Error for ForgeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forge_errors_explain_themselves() {
        let messages = [
            ForgeError::NoForge,
            ForgeError::Unsupported("gitlab.acseo.co".into()),
            ForgeError::NoToken("gh: not logged in".into()),
            ForgeError::Failed("Bad credentials".into()),
        ]
        .map(|error| error.to_string());

        assert_eq!(
            messages,
            [
                "this project has no known forge",
                "gitlab.acseo.co is not supported yet",
                "no token for the forge: gh: not logged in",
                "the forge did not answer: Bad credentials",
            ]
        );
    }
}
