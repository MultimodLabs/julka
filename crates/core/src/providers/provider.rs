use crate::agent::{AgentCommand, AgentEvent, AgentLaunch};
use crate::process::CommandSpec;
use crate::providers::DecodeError;

pub trait Provider {
    fn launch_command(&self, launch: &AgentLaunch) -> CommandSpec;
    fn decode(&self, line: &str) -> Result<Vec<AgentEvent>, DecodeError>;
    fn encode(&self, command: &AgentCommand) -> String;
}
