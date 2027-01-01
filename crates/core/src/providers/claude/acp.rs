use std::path::PathBuf;
use std::sync::Arc;

use agent_client_protocol::v1::schema::Meta;
use serde_json::json;

use crate::acp::SessionSetup;
use crate::agent::AgentLaunch;
use crate::process::CommandSpec;
use crate::providers::AgentProfile;
use crate::providers::claude::ClaudeDialect;
use crate::providers::npm::NpmPackage;

pub const ADAPTER_PACKAGE: NpmPackage = NpmPackage {
    name: "@agentclientprotocol/claude-agent-acp",
    version: "0.116.0",
};
const ASK_BEFORE_ACTING: &str = "default";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClaudeAcp {
    adapter: Option<PathBuf>,
}

impl ClaudeAcp {
    pub fn installed(entry: impl Into<PathBuf>) -> Self {
        Self {
            adapter: Some(entry.into()),
        }
    }

    fn program(&self) -> (String, Vec<String>) {
        match &self.adapter {
            Some(entry) => ("node".into(), vec![entry.display().to_string()]),
            None => (
                "npx".into(),
                vec!["--yes".into(), ADAPTER_PACKAGE.to_string()],
            ),
        }
    }
}

impl AgentProfile for ClaudeAcp {
    fn command(&self, launch: &AgentLaunch) -> CommandSpec {
        let (program, args) = self.program();
        CommandSpec {
            program,
            args,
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
            project: launch.project.clone(),
            cwd: launch.working_dir.clone(),
            resume: launch.resume_session.clone(),
            mode: Some(ASK_BEFORE_ACTING.into()),
            model: launch.model.clone(),
            meta: without_remote_control(),
            dialect: Arc::new(ClaudeDialect),
            owner: launch.owner,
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
    use crate::agent::{ConversationKind, Owner, TaskId};

    fn launch() -> AgentLaunch {
        AgentLaunch::in_dir("/repo")
    }

    #[test]
    fn claude_runs_through_the_pinned_acp_adapter_in_the_project() {
        assert_eq!(
            ClaudeAcp::default().command(&launch()),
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
    fn an_installed_adapter_runs_straight_with_node() {
        let claude = ClaudeAcp::installed("/data/adapter/dist/index.js");

        assert_eq!(
            claude.command(&launch()),
            CommandSpec {
                program: "node".into(),
                args: vec!["/data/adapter/dist/index.js".into()],
                env: vec![],
                cwd: "/repo".into(),
            }
        );
    }

    #[test]
    fn the_adapter_package_is_the_pinned_one() {
        assert_eq!(
            ADAPTER_PACKAGE.to_string(),
            "@agentclientprotocol/claude-agent-acp@0.116.0"
        );
    }

    #[test]
    fn an_account_runs_claude_with_its_own_configuration() {
        let launch = AgentLaunch {
            account_home: Some(PathBuf::from("/accounts/work")),
            ..launch()
        };

        assert_eq!(
            ClaudeAcp::default().command(&launch).env,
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

        let setup = ClaudeAcp::default().session_setup(&launch);

        assert_eq!(setup.cwd, PathBuf::from("/repo"));
        assert_eq!(setup.resume.as_deref(), Some("earlier"));
        assert_eq!(setup.mode.as_deref(), Some("default"));
        assert_eq!(setup.model.as_deref(), Some("haiku"));
        assert_eq!(
            setup.meta,
            json!({"claudeCode": {"options": {"settings": {"remoteControlAtStartup": false}}}})
                .as_object()
                .cloned()
        );
        assert!(
            setup
                .dialect
                .read_prompt("[Request interrupted by user]")
                .interrupted
        );
        let rate_limit =
            json!({"_claude/rateLimit": {"rateLimitType": "five_hour", "resetsAt": 1796853000}});
        assert!(
            setup
                .dialect
                .read_usage(rate_limit.as_object().unwrap())
                .is_some()
        );
    }

    #[test]
    fn claude_keeps_the_task_it_works_for() {
        let owner = Owner {
            task: TaskId(7),
            kind: ConversationKind::Build,
        };
        let launch = AgentLaunch {
            owner: Some(owner),
            ..launch()
        };

        let setup = ClaudeAcp::default().session_setup(&launch);

        assert_eq!(setup.owner, Some(owner));
    }
}
