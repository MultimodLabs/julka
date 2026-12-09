use std::fmt;
use std::io;
use std::path::Path;
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{InitializeRequest, ListSessionsRequest, SessionInfo};
use agent_client_protocol::{Agent, Client, Error};
use tokio::time::timeout;

use crate::acp::AgentLauncher;
use crate::agent::PastSession;
use crate::process::{AgentHandle, CommandSpec};

#[derive(Debug)]
pub enum ListError {
    Launch(io::Error),
    CannotList,
    TimedOut,
    Agent(Error),
}

impl fmt::Display for ListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ListError::Launch(error) => write!(f, "the agent could not start: {error}"),
            ListError::CannotList => write!(f, "this agent cannot list its sessions"),
            ListError::TimedOut => write!(f, "the agent did not answer in time"),
            ListError::Agent(error) => write!(f, "the agent could not list its sessions: {error}"),
        }
    }
}

impl std::error::Error for ListError {}

impl From<Error> for ListError {
    fn from(error: Error) -> Self {
        ListError::Agent(error)
    }
}

pub(crate) async fn list_sessions<L: AgentLauncher>(
    launcher: &L,
    command: &CommandSpec,
    cwd: &Path,
    answer_timeout: Duration,
) -> Result<Vec<PastSession>, ListError> {
    let (transport, mut handle) = launcher.launch(command).await.map_err(ListError::Launch)?;
    let listed = Client
        .v1()
        .name("julka")
        .connect_with(transport, async |agent: ConnectionTo<Agent>| {
            Ok(timeout(answer_timeout, every_page(&agent, cwd)).await)
        })
        .await;
    let _ = handle.stop().await;
    listed
        .map_err(ListError::Agent)
        .and_then(|within| within.unwrap_or(Err(ListError::TimedOut)))
}

async fn every_page(
    agent: &ConnectionTo<Agent>,
    cwd: &Path,
) -> Result<Vec<PastSession>, ListError> {
    let initialized = agent
        .send_request(InitializeRequest::new(ProtocolVersion::V1))
        .block_task()
        .await?;
    if initialized
        .agent_capabilities
        .session_capabilities
        .list
        .is_none()
    {
        return Err(ListError::CannotList);
    }
    let mut sessions = Vec::new();
    let mut cursor = None;
    loop {
        let page = agent
            .send_request(
                ListSessionsRequest::new()
                    .cwd(cwd.to_path_buf())
                    .cursor(cursor),
            )
            .block_task()
            .await?;
        sessions.extend(page.sessions.into_iter().map(past_session));
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(sessions);
        }
    }
}

fn past_session(info: SessionInfo) -> PastSession {
    PastSession {
        id: info.session_id.to_string(),
        title: info.title,
        updated_at: info.updated_at,
    }
}
