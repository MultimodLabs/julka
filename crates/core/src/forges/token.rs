use tokio::process::Command;

use super::ForgeError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub trait TokenSource {
    fn token(&self) -> impl Future<Output = Result<String, ForgeError>> + Send;
}

pub struct TokenCommand {
    program: String,
    args: Vec<String>,
}

impl TokenCommand {
    pub fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_string(),
            args: args.iter().map(ToString::to_string).collect(),
        }
    }

    pub fn gh() -> Self {
        Self::new("gh", &["auth", "token", "--hostname", "github.com"])
    }
}

impl TokenSource for TokenCommand {
    async fn token(&self) -> Result<String, ForgeError> {
        let mut command = Command::new(&self.program);
        command.args(&self.args).kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let output = command
            .output()
            .await
            .map_err(|error| ForgeError::NoToken(format!("{}: {error}", self.program)))?;
        let printed = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if output.status.success() && !printed.is_empty() {
            Ok(printed)
        } else {
            let complaint = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(ForgeError::NoToken(if complaint.is_empty() {
                format!("{} printed no token", self.program)
            } else {
                complaint
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_token_is_what_the_command_prints() {
        let token = TokenCommand::new("git", &["--version"])
            .token()
            .await
            .unwrap();

        assert!(token.starts_with("git version"), "{token}");
    }

    #[tokio::test]
    async fn a_command_that_fails_gives_no_token_and_says_why() {
        let token = TokenCommand::new("git", &["--no-such-option"])
            .token()
            .await;

        assert!(
            matches!(&token, Err(ForgeError::NoToken(reason)) if reason.contains("no-such-option")),
            "{token:?}"
        );
    }

    #[tokio::test]
    async fn a_missing_program_gives_no_token() {
        let token = TokenCommand::new("julka-no-such-program", &[])
            .token()
            .await;

        assert!(
            matches!(&token, Err(ForgeError::NoToken(reason)) if reason.starts_with("julka-no-such-program")),
            "{token:?}"
        );
    }

    #[test]
    fn the_github_token_comes_from_the_gh_cli() {
        let gh = TokenCommand::gh();

        assert_eq!(
            (gh.program.as_str(), gh.args.join(" ")),
            ("gh", "auth token --hostname github.com".to_string())
        );
    }

    #[tokio::test]
    async fn a_command_that_prints_nothing_says_so() {
        let token = TokenCommand::new("git", &["config", "--global", "--get", "julka.nothing"])
            .token()
            .await;

        assert_eq!(
            token,
            Err(ForgeError::NoToken("git printed no token".into()))
        );
    }
}
