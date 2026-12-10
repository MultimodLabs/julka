use agent_client_protocol::v1::schema::Meta;
use serde_json::json;

use crate::acp::SessionSetup;
use crate::agent::AgentLaunch;
use crate::process::CommandSpec;
use crate::providers::{AgentProfile, Transcript};

const ADAPTER: &str = "@agentclientprotocol/claude-agent-acp@0.116.0";
const ASK_BEFORE_ACTING: &str = "default";

pub struct ClaudeAcp;

impl AgentProfile for ClaudeAcp {
    fn command(&self, launch: &AgentLaunch) -> CommandSpec {
        CommandSpec {
            program: "npx".into(),
            args: vec!["--yes".into(), ADAPTER.into()],
            env: launch
                .account_home
                .iter()
                .map(|home| ("CLAUDE_CONFIG_DIR".into(), home.display().to_string()))
                .collect(),
            cwd: launch.working_dir.clone(),
        }
    }

    fn session_setup(&self, launch: &AgentLaunch) -> SessionSetup {
        SessionSetup {
            cwd: launch.working_dir.clone(),
            resume: launch.resume_session.clone(),
            mode: Some(ASK_BEFORE_ACTING.into()),
            model: launch.model.clone(),
            meta: without_remote_control(),
            transcript: Transcript::Claude,
        }
    }
}

fn without_remote_control() -> Option<Meta> {
    json!({"claudeCode": {"options": {"settings": {"remoteControlAtStartup": false}}}})
        .as_object()
        .cloned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn launch() -> AgentLaunch {
        AgentLaunch::in_dir("/repo")
    }

    #[test]
    fn claude_runs_through_the_pinned_acp_adapter_in_the_project() {
        assert_eq!(
            ClaudeAcp.command(&launch()),
            CommandSpec {
                program: "npx".into(),
                args: vec![
                    "--yes".into(),
                    "@agentclientprotocol/claude-agent-acp@0.116.0".into()
                ],
                env: vec![],
                cwd: "/repo".into(),
            }
        );
    }

    #[test]
    fn an_account_runs_claude_with_its_own_configuration() {
        let launch = AgentLaunch {
            account_home: Some(PathBuf::from("/accounts/work")),
            ..launch()
        };

        assert_eq!(
            ClaudeAcp.command(&launch).env,
            [("CLAUDE_CONFIG_DIR".into(), "/accounts/work".into())]
        );
    }

    #[test]
    fn claude_asks_before_acting_and_keeps_the_chosen_model() {
        let launch = AgentLaunch {
            model: Some("haiku".into()),
            resume_session: Some("earlier".into()),
            ..launch()
        };

        assert_eq!(
            ClaudeAcp.session_setup(&launch),
            SessionSetup {
                cwd: "/repo".into(),
                resume: Some("earlier".into()),
                mode: Some("default".into()),
                model: Some("haiku".into()),
                transcript: Transcript::Claude,
                meta: json!({
                    "claudeCode": {"options": {"settings": {"remoteControlAtStartup": false}}}
                })
                .as_object()
                .cloned(),
            }
        );
    }
}
