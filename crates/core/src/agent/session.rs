use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::agent::DecodeError;
use crate::agent::{AgentEvent, Owner, TaskId};

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, serde::Deserialize, specta::Type)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(pub u32);

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, serde::Deserialize, specta::Type),
    serde(
        tag = "type",
        rename_all = "snake_case",
        rename_all_fields = "camelCase"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionOrder {
    SendPrompt { text: String },
    Allow { request_id: String },
    Deny { request_id: String, message: String },
    ChooseModel { model: String },
    Stop,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq)]
pub struct SessionUpdate {
    pub session: SessionId,
    pub seq: u32,
    pub change: SessionChange,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq)]
pub struct RunningSession {
    pub id: SessionId,
    pub project: PathBuf,
    pub working_dir: PathBuf,
    pub resumed: Option<String>,
    pub owner: Option<Owner>,
    pub changes: Vec<SessionChange>,
    pub seq: u32,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(
        tag = "type",
        rename_all = "snake_case",
        rename_all_fields = "camelCase"
    )
)]
#[derive(Debug, Clone, PartialEq)]
pub enum SessionChange {
    Agent {
        event: AgentEvent,
    },
    Unreadable {
        error: DecodeError,
    },
    OrderFailed {
        order: SessionOrder,
        reason: String,
    },
    Ordered {
        order: SessionOrder,
    },
    Crashed {
        reason: String,
        error_output: Vec<String>,
    },
    Ended {
        error_output: Vec<String>,
    },
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastSession {
    pub id: String,
    pub cwd: String,
    pub title: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownSession(pub SessionId);

impl fmt::Display for UnknownSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "no running session with id {}", self.0.0)
    }
}

impl std::error::Error for UnknownSession {}

#[derive(Debug)]
pub enum StartError {
    AlreadyRunning(SessionId),
    LimitReached {
        limit: usize,
    },
    TaskBusy(TaskId),
    ShuttingDown,
    Launch(io::Error),
    Open {
        reason: String,
        error_output: Vec<String>,
    },
}

impl fmt::Display for StartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning(session) => {
                write!(formatter, "session {} is already running", session.0)
            }
            Self::LimitReached { limit } => write!(
                formatter,
                "{limit} agents are already running, the most Julka runs at once"
            ),
            Self::TaskBusy(TaskId(task)) => {
                write!(formatter, "task {task} already has an agent running")
            }
            Self::ShuttingDown => write!(formatter, "Julka is quitting"),
            Self::Launch(error) => write!(formatter, "the agent could not start: {error}"),
            Self::Open {
                reason,
                error_output,
            } => {
                write!(formatter, "{reason}")?;
                error_output
                    .iter()
                    .try_for_each(|line| write!(formatter, "\n{line}"))
            }
        }
    }
}

impl std::error::Error for StartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Launch(error) => Some(error),
            Self::AlreadyRunning(_)
            | Self::LimitReached { .. }
            | Self::TaskBusy(_)
            | Self::ShuttingDown
            | Self::Open { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_errors_explain_themselves() {
        let launch = StartError::Launch(io::Error::other("claude not found"));

        assert_eq!(
            StartError::AlreadyRunning(SessionId(3)).to_string(),
            "session 3 is already running"
        );
        assert_eq!(StartError::ShuttingDown.to_string(), "Julka is quitting");
        assert_eq!(
            StartError::LimitReached { limit: 3 }.to_string(),
            "3 agents are already running, the most Julka runs at once"
        );
        assert_eq!(
            StartError::TaskBusy(TaskId(7)).to_string(),
            "task 7 already has an agent running"
        );
        assert_eq!(
            launch.to_string(),
            "the agent could not start: claude not found"
        );
        assert!(std::error::Error::source(&launch).is_some());
        assert!(std::error::Error::source(&StartError::AlreadyRunning(SessionId(3))).is_none());
    }

    #[test]
    fn a_session_that_did_not_open_explains_why_with_the_agent_output() {
        let not_opened = StartError::Open {
            reason: "the agent could not open the session: Authentication required".into(),
            error_output: vec!["Not logged in".into(), "Run /login".into()],
        };

        assert_eq!(
            not_opened.to_string(),
            "the agent could not open the session: Authentication required\nNot logged in\nRun /login"
        );
        assert!(std::error::Error::source(&not_opened).is_none());
    }

    #[test]
    fn an_unknown_session_explains_itself() {
        assert_eq!(
            UnknownSession(SessionId(7)).to_string(),
            "no running session with id 7"
        );
    }
}
