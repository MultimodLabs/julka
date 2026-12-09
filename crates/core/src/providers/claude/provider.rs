use crate::agent::{AgentCommand, AgentEvent, AgentLaunch};
use crate::process::CommandSpec;
use crate::providers::claude::{ClaudeStreamDecoder, ClaudeStreamEncoder};
use crate::providers::{DecodeError, Provider};

const STREAM_JSON_ARGS: [&str; 8] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--permission-prompt-tool",
    "stdio",
];

pub struct ClaudeProvider {
    program: String,
}

impl Default for ClaudeProvider {
    fn default() -> Self {
        Self::with_program("claude")
    }
}

impl ClaudeProvider {
    pub fn with_program(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl Provider for ClaudeProvider {
    fn launch_command(&self, launch: &AgentLaunch) -> CommandSpec {
        CommandSpec {
            program: self.program.clone(),
            args: launch_args(launch),
            env: launch_env(launch),
            cwd: launch.working_dir.clone(),
        }
    }

    fn decode(&self, line: &str) -> Result<Vec<AgentEvent>, DecodeError> {
        ClaudeStreamDecoder.decode(line)
    }

    fn encode(&self, command: &AgentCommand) -> String {
        ClaudeStreamEncoder.encode(command)
    }
}

fn launch_args(launch: &AgentLaunch) -> Vec<String> {
    let mut args: Vec<String> = STREAM_JSON_ARGS.map(String::from).into();
    if let Some(model) = &launch.model {
        args.extend(["--model".into(), model.clone()]);
    }
    if let Some(session_id) = &launch.resume_session {
        args.extend(["--resume".into(), session_id.clone()]);
    }
    args
}

fn launch_env(launch: &AgentLaunch) -> Vec<(String, String)> {
    launch
        .account_home
        .iter()
        .map(|home| ("CLAUDE_CONFIG_DIR".into(), home.display().to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::ClaudeProvider;
    use crate::agent::{AgentCommand, AgentEvent, AgentLaunch, AgentState};
    use crate::process::CommandSpec;
    use crate::providers::Provider;

    fn launch_in_repo() -> AgentLaunch {
        AgentLaunch::in_dir("/repo")
    }

    #[test]
    fn claude_is_launched_in_stream_json_mode_with_permissions_asked_on_stdio() {
        assert_eq!(
            ClaudeProvider::default().launch_command(&launch_in_repo()),
            CommandSpec {
                program: "claude".into(),
                args: [
                    "-p",
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--permission-prompt-tool",
                    "stdio",
                ]
                .map(String::from)
                .into(),
                env: vec![],
                cwd: PathBuf::from("/repo"),
            }
        );
    }

    #[test]
    fn the_account_home_becomes_the_claude_config_dir() {
        let launch = AgentLaunch {
            account_home: Some(PathBuf::from("/accounts/claude-b")),
            ..launch_in_repo()
        };

        let command = ClaudeProvider::default().launch_command(&launch);

        assert_eq!(
            command.env,
            vec![("CLAUDE_CONFIG_DIR".into(), "/accounts/claude-b".into())]
        );
    }

    #[test]
    fn model_and_resumed_session_are_passed_as_options() {
        let launch = AgentLaunch {
            model: Some("haiku".into()),
            resume_session: Some("s1".into()),
            ..launch_in_repo()
        };

        let command = ClaudeProvider::default().launch_command(&launch);

        assert_eq!(command.args[8..], ["--model", "haiku", "--resume", "s1"]);
    }

    #[test]
    fn a_custom_program_path_can_be_used() {
        let provider = ClaudeProvider::with_program("/opt/claude/bin/claude");

        assert_eq!(
            provider.launch_command(&launch_in_repo()).program,
            "/opt/claude/bin/claude"
        );
    }

    #[test]
    fn the_provider_decodes_claude_output() {
        let line = r#"{"type":"system","subtype":"session_state_changed","state":"running"}"#;

        assert_eq!(
            ClaudeProvider::default().decode(line),
            Ok(vec![AgentEvent::StateChanged {
                state: AgentState::Working
            }])
        );
    }

    #[test]
    fn the_provider_encodes_commands_for_claude() {
        let line = ClaudeProvider::default().encode(&AgentCommand::SendPrompt("hi".into()));

        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&line).unwrap(),
            json!({"type": "user", "message": {"role": "user", "content": "hi"}})
        );
    }
}
