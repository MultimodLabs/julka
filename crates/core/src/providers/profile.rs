use crate::acp::SessionSetup;
use crate::agent::AgentLaunch;
use crate::process::CommandSpec;

pub trait AgentProfile {
    fn command(&self, launch: &AgentLaunch) -> CommandSpec;
    fn session_setup(&self, launch: &AgentLaunch) -> SessionSetup;
}
