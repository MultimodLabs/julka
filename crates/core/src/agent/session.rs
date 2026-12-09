use std::collections::HashMap;
use std::fmt;
use std::io;

use serde_json::Value;

use crate::agent::{AgentCommand, AgentEvent, AgentLaunch, PermissionDecision};
use crate::process::{AgentProcess, ProcessRunner};
use crate::providers::{DecodeError, Provider};

#[derive(Debug, Clone, PartialEq)]
pub enum SessionOutput {
    Events(Vec<AgentEvent>),
    Unreadable(DecodeError),
}

#[derive(Debug)]
pub enum SessionError {
    UnknownRequest(String),
    Io(io::Error),
}

impl fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRequest(request_id) => {
                write!(formatter, "no pending request with id `{request_id}`")
            }
            Self::Io(error) => write!(formatter, "agent process error: {error}"),
        }
    }
}

impl std::error::Error for SessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::UnknownRequest(_) => None,
        }
    }
}

impl From<io::Error> for SessionError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct AgentSession<P: Provider, A: AgentProcess> {
    provider: P,
    process: A,
    pending_permissions: HashMap<String, Value>,
    session_id: Option<String>,
    stopping: bool,
}

impl<P: Provider, A: AgentProcess> AgentSession<P, A> {
    pub async fn start<R: ProcessRunner<Process = A>>(
        provider: P,
        runner: &R,
        launch: &AgentLaunch,
    ) -> io::Result<Self> {
        let process = runner.start(&provider.launch_command(launch)).await?;
        Ok(Self {
            provider,
            process,
            pending_permissions: HashMap::new(),
            session_id: None,
            stopping: false,
        })
    }

    pub async fn send_prompt(&mut self, text: &str) -> io::Result<()> {
        self.send(&AgentCommand::SendPrompt(text.to_owned())).await
    }

    pub async fn next_output(&mut self) -> io::Result<Option<SessionOutput>> {
        let line = self.wait_for_line().await?;
        self.handle_line(line).await
    }

    pub(crate) async fn wait_for_line(&mut self) -> io::Result<Option<String>> {
        self.process.read_line().await
    }

    pub(crate) async fn handle_line(
        &mut self,
        line: Option<String>,
    ) -> io::Result<Option<SessionOutput>> {
        let Some(line) = line else {
            self.pending_permissions.clear();
            return Ok(None);
        };
        match self.provider.decode(&line) {
            Ok(events) => Ok(Some(SessionOutput::Events(self.track(events).await?))),
            Err(error) => Ok(Some(SessionOutput::Unreadable(error))),
        }
    }

    pub async fn allow(&mut self, request_id: &str) -> Result<(), SessionError> {
        let input = self.pending_input(request_id)?;
        self.resolve(request_id, PermissionDecision::Allow { input })
            .await
    }

    pub async fn deny(&mut self, request_id: &str, message: &str) -> Result<(), SessionError> {
        self.pending_input(request_id)?;
        let decision = PermissionDecision::Deny {
            message: message.to_owned(),
        };
        self.resolve(request_id, decision).await
    }

    pub async fn stop(&mut self) -> io::Result<()> {
        self.stopping = true;
        self.pending_permissions.clear();
        self.process.stop().await
    }

    pub fn error_output(&self) -> Vec<String> {
        self.process.error_output()
    }

    async fn track(&mut self, events: Vec<AgentEvent>) -> io::Result<Vec<AgentEvent>> {
        let mut kept = Vec::with_capacity(events.len());
        for event in events {
            if self.keep(&event).await? {
                kept.push(event);
            }
        }
        Ok(kept)
    }

    async fn keep(&mut self, event: &AgentEvent) -> io::Result<bool> {
        if self.stopping {
            return Ok(!awaits_an_answer(event));
        }
        match event {
            AgentEvent::FromSubagent { event, .. } => {
                self.track_request(event).await?;
                Ok(true)
            }
            AgentEvent::PromptCompleted { .. } => {
                self.pending_permissions.clear();
                Ok(true)
            }
            AgentEvent::SessionStarted { session_id, .. } => {
                Ok(self.session_id.replace(session_id.clone()).as_ref() != Some(session_id))
            }
            other => {
                self.track_request(other).await?;
                Ok(true)
            }
        }
    }

    async fn track_request(&mut self, event: &AgentEvent) -> io::Result<()> {
        match event {
            AgentEvent::PermissionRequested {
                request_id, input, ..
            } => {
                self.pending_permissions
                    .insert(request_id.clone(), input.clone());
                Ok(())
            }
            AgentEvent::RequestCancelled { request_id } => {
                self.pending_permissions.remove(request_id);
                Ok(())
            }
            AgentEvent::UnsupportedRequest { request_id, kind } => {
                self.refuse(request_id, kind.as_deref()).await
            }
            _ => Ok(()),
        }
    }

    async fn refuse(&mut self, request_id: &str, kind: Option<&str>) -> io::Result<()> {
        let reason = format!(
            "Julka does not handle {} requests",
            kind.unwrap_or("unknown")
        );
        self.send(&AgentCommand::RejectRequest {
            request_id: request_id.to_owned(),
            reason,
        })
        .await
    }

    fn pending_input(&self, request_id: &str) -> Result<Value, SessionError> {
        self.pending_permissions
            .get(request_id)
            .cloned()
            .ok_or_else(|| SessionError::UnknownRequest(request_id.to_owned()))
    }

    async fn resolve(
        &mut self,
        request_id: &str,
        decision: PermissionDecision,
    ) -> Result<(), SessionError> {
        self.send(&AgentCommand::ResolvePermission {
            request_id: request_id.to_owned(),
            decision,
        })
        .await?;
        self.pending_permissions.remove(request_id);
        Ok(())
    }

    async fn send(&mut self, command: &AgentCommand) -> io::Result<()> {
        let line = self.provider.encode(command);
        self.process.write_line(&line).await
    }
}

fn awaits_an_answer(event: &AgentEvent) -> bool {
    match event {
        AgentEvent::FromSubagent { event, .. } => awaits_an_answer(event),
        AgentEvent::PermissionRequested { .. }
        | AgentEvent::UnsupportedRequest { .. }
        | AgentEvent::RequestCancelled { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::io;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use serde_json::{Value, json};

    use super::*;
    use crate::agent::{AgentEvent, AgentLaunch, AgentState};
    use crate::process::{AgentProcess, CommandSpec, ProcessRunner};
    use crate::providers::claude::ClaudeProvider;

    #[derive(Default)]
    struct ProcessLog {
        started: Vec<CommandSpec>,
        written: Vec<String>,
        stopped: bool,
        writes_fail: bool,
    }

    #[derive(Clone, Copy, Default)]
    struct Breakage {
        launch: bool,
        output: bool,
        input: bool,
    }

    struct FakeRunner {
        output: Mutex<VecDeque<String>>,
        log: Arc<Mutex<ProcessLog>>,
        breakage: Breakage,
    }

    struct FakeProcess {
        output: VecDeque<String>,
        log: Arc<Mutex<ProcessLog>>,
        breakage: Breakage,
    }

    fn broken() -> io::Error {
        io::Error::other("broken pipe")
    }

    impl ProcessRunner for FakeRunner {
        type Process = FakeProcess;

        async fn start(&self, command: &CommandSpec) -> io::Result<FakeProcess> {
            if self.breakage.launch {
                return Err(broken());
            }
            self.log.lock().unwrap().started.push(command.clone());
            Ok(FakeProcess {
                output: std::mem::take(&mut *self.output.lock().unwrap()),
                log: self.log.clone(),
                breakage: self.breakage,
            })
        }
    }

    impl AgentProcess for FakeProcess {
        async fn read_line(&mut self) -> io::Result<Option<String>> {
            if self.breakage.output {
                return Err(broken());
            }
            Ok(self.output.pop_front())
        }

        async fn write_line(&mut self, line: &str) -> io::Result<()> {
            if self.breakage.input || self.log.lock().unwrap().writes_fail {
                return Err(broken());
            }
            self.log.lock().unwrap().written.push(line.to_owned());
            Ok(())
        }

        fn error_output(&self) -> Vec<String> {
            vec!["Not logged in".into()]
        }

        async fn stop(&mut self) -> io::Result<()> {
            self.log.lock().unwrap().stopped = true;
            Ok(())
        }
    }

    async fn try_start(
        output: &[&str],
        breakage: Breakage,
    ) -> (
        io::Result<AgentSession<ClaudeProvider, FakeProcess>>,
        Arc<Mutex<ProcessLog>>,
    ) {
        let log = Arc::new(Mutex::new(ProcessLog::default()));
        let runner = FakeRunner {
            output: Mutex::new(output.iter().map(|line| line.to_string()).collect()),
            log: log.clone(),
            breakage,
        };
        let launch = AgentLaunch::in_dir("/repo");
        (
            AgentSession::start(ClaudeProvider::default(), &runner, &launch).await,
            log,
        )
    }

    async fn start_session(
        output: &[&str],
    ) -> (
        AgentSession<ClaudeProvider, FakeProcess>,
        Arc<Mutex<ProcessLog>>,
    ) {
        let (session, log) = try_start(output, Breakage::default()).await;
        (session.unwrap(), log)
    }

    async fn start_broken_session(
        output: &[&str],
        breakage: Breakage,
    ) -> AgentSession<ClaudeProvider, FakeProcess> {
        try_start(output, breakage).await.0.unwrap()
    }

    fn written(log: &Arc<Mutex<ProcessLog>>) -> Vec<Value> {
        log.lock()
            .unwrap()
            .written
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    const PERMISSION_REQUEST: &str = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"touch a"}}}"#;

    #[tokio::test]
    async fn starting_a_session_launches_the_provider_command() {
        let (_, log) = start_session(&[]).await;

        let started = &log.lock().unwrap().started;
        assert_eq!(started.len(), 1);
        assert_eq!(started[0].program, "claude");
        assert_eq!(started[0].cwd, PathBuf::from("/repo"));
    }

    #[tokio::test]
    async fn a_prompt_is_written_to_the_agent() {
        let (mut session, log) = start_session(&[]).await;

        session.send_prompt("Fix the build").await.unwrap();

        assert_eq!(
            written(&log),
            vec![json!({"type": "user", "message": {"role": "user", "content": "Fix the build"}})]
        );
    }

    #[tokio::test]
    async fn agent_output_is_decoded_into_events() {
        let (mut session, _) = start_session(&[
            r#"{"type":"system","subtype":"session_state_changed","state":"running"}"#,
        ])
        .await;

        assert_eq!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Events(vec![AgentEvent::StateChanged {
                state: AgentState::Working
            }]))
        );
    }

    #[tokio::test]
    async fn the_session_ends_when_the_agent_stops_writing() {
        let (mut session, _) = start_session(&[]).await;

        assert_eq!(session.next_output().await.unwrap(), None);
    }

    #[tokio::test]
    async fn an_unreadable_line_is_reported_and_the_session_goes_on() {
        let (mut session, _) = start_session(&[
            "Warning: something odd",
            r#"{"type":"system","subtype":"session_state_changed","state":"idle"}"#,
        ])
        .await;

        assert!(matches!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Unreadable(_))
        ));
        assert_eq!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Events(vec![AgentEvent::StateChanged {
                state: AgentState::Idle
            }]))
        );
    }

    #[tokio::test]
    async fn allowing_a_permission_runs_the_requested_input() {
        let (mut session, log) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();

        session.allow("r1").await.unwrap();

        assert_eq!(
            written(&log),
            vec![json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": "r1",
                "response": {"behavior": "allow", "updatedInput": {"command": "touch a"}}
            }})]
        );
    }

    #[tokio::test]
    async fn denying_a_permission_sends_the_reason() {
        let (mut session, log) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();

        session.deny("r1", "Not now").await.unwrap();

        assert_eq!(
            written(&log),
            vec![json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": "r1",
                "response": {"behavior": "deny", "message": "Not now"}
            }})]
        );
    }

    #[tokio::test]
    async fn a_permission_can_only_be_answered_once() {
        let (mut session, _) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();
        session.deny("r1", "Not now").await.unwrap();

        assert!(matches!(
            session.allow("r1").await,
            Err(SessionError::UnknownRequest(id)) if id == "r1"
        ));
    }

    #[tokio::test]
    async fn an_unknown_permission_cannot_be_answered() {
        let (mut session, _) = start_session(&[]).await;

        assert!(matches!(
            session.deny("r9", "No").await,
            Err(SessionError::UnknownRequest(_))
        ));
    }

    #[tokio::test]
    async fn a_cancelled_permission_can_no_longer_be_answered() {
        let (mut session, _) = start_session(&[
            PERMISSION_REQUEST,
            r#"{"type":"control_cancel_request","request_id":"r1"}"#,
        ])
        .await;
        session.next_output().await.unwrap();
        session.next_output().await.unwrap();

        assert!(session.allow("r1").await.is_err());
    }

    #[tokio::test]
    async fn an_unsupported_request_is_refused_right_away() {
        let (mut session, log) = start_session(&[
            r#"{"type":"control_request","request_id":"r2","request":{"subtype":"hook_callback"}}"#,
        ])
        .await;

        session.next_output().await.unwrap();

        assert_eq!(
            written(&log),
            vec![json!({"type": "control_response", "response": {
                "subtype": "error", "request_id": "r2",
                "error": "Julka does not handle hook_callback requests"
            }})]
        );
    }

    #[tokio::test]
    async fn a_repeated_session_start_is_reported_once() {
        let init = r#"{"type":"system","subtype":"init","session_id":"s1","model":"m"}"#;
        let (mut session, _) = start_session(&[init, init]).await;

        session.next_output().await.unwrap();

        assert_eq!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Events(vec![]))
        );
    }

    #[tokio::test]
    async fn stopping_the_session_stops_the_agent() {
        let (mut session, log) = start_session(&[]).await;

        session.stop().await.unwrap();

        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn requests_arriving_after_a_stop_are_dropped() {
        let (mut session, log) = start_session(&[
            PERMISSION_REQUEST,
            r#"{"type":"control_request","request_id":"r2","request":{"subtype":"hook_callback"}}"#,
            r#"{"type":"control_request","request_id":"r5","parent_tool_use_id":"task-1","request":{"subtype":"can_use_tool","tool_name":"Read","input":{"file_path":"a"}}}"#,
        ])
        .await;
        session.stop().await.unwrap();

        for _ in 0..3 {
            assert_eq!(
                session.next_output().await.unwrap(),
                Some(SessionOutput::Events(vec![]))
            );
        }
        assert!(written(&log).is_empty());
        assert!(session.allow("r1").await.is_err());
    }

    #[tokio::test]
    async fn the_last_answer_after_a_stop_is_still_given() {
        let (mut session, _) = start_session(&[
            r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#,
        ])
        .await;
        session.stop().await.unwrap();

        assert!(matches!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Events(events)) if !events.is_empty()
        ));
    }

    #[tokio::test]
    async fn a_session_fails_to_start_when_the_agent_cannot_be_launched() {
        let breakage = Breakage {
            launch: true,
            ..Breakage::default()
        };

        assert!(try_start(&[], breakage).await.0.is_err());
    }

    #[tokio::test]
    async fn a_broken_agent_output_is_an_error() {
        let breakage = Breakage {
            output: true,
            ..Breakage::default()
        };
        let mut session = start_broken_session(&[], breakage).await;

        assert!(session.next_output().await.is_err());
    }

    #[tokio::test]
    async fn a_permission_answer_fails_when_the_agent_input_is_broken() {
        let breakage = Breakage {
            input: true,
            ..Breakage::default()
        };
        let mut session = start_broken_session(&[PERMISSION_REQUEST], breakage).await;
        session.next_output().await.unwrap();

        assert!(matches!(
            session.allow("r1").await,
            Err(SessionError::Io(_))
        ));
    }

    #[tokio::test]
    async fn refusing_an_unsupported_request_fails_when_the_agent_input_is_broken() {
        let breakage = Breakage {
            input: true,
            ..Breakage::default()
        };
        let mut session = start_broken_session(
            &[
                r#"{"type":"control_request","request_id":"r2","request":{"subtype":"hook_callback"}}"#,
            ],
            breakage,
        ).await;

        assert!(session.next_output().await.is_err());
    }

    #[tokio::test]
    async fn a_request_without_kind_is_refused_as_unknown() {
        let (mut session, log) =
            start_session(&[r#"{"type":"control_request","request_id":"r3","request":{}}"#]).await;

        session.next_output().await.unwrap();

        assert_eq!(
            written(&log)[0]["response"]["error"],
            "Julka does not handle unknown requests"
        );
    }

    #[tokio::test]
    async fn session_errors_explain_themselves() {
        assert_eq!(
            SessionError::UnknownRequest("r9".into()).to_string(),
            "no pending request with id `r9`"
        );
        assert_eq!(
            SessionError::from(broken()).to_string(),
            "agent process error: broken pipe"
        );
    }

    #[tokio::test]
    async fn the_agent_error_output_explains_why_it_stopped() {
        let (session, _) = start_session(&[]).await;

        assert_eq!(session.error_output(), vec!["Not logged in".to_string()]);
    }

    #[tokio::test]
    async fn a_permission_answer_that_could_not_be_written_can_be_retried() {
        let (mut session, log) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();
        log.lock().unwrap().writes_fail = true;
        assert!(session.allow("r1").await.is_err());
        log.lock().unwrap().writes_fail = false;

        assert!(session.allow("r1").await.is_ok());
    }

    #[tokio::test]
    async fn an_io_session_error_keeps_its_cause() {
        use std::error::Error;

        assert!(SessionError::from(broken()).source().is_some());
        assert!(SessionError::UnknownRequest("r9".into()).source().is_none());
    }

    const SUBAGENT_PERMISSION_REQUEST: &str = r#"{"type":"control_request","request_id":"r5","parent_tool_use_id":"task-1","request":{"subtype":"can_use_tool","tool_name":"Read","input":{"file_path":"a"}}}"#;

    #[tokio::test]
    async fn a_subagent_permission_can_be_answered() {
        let (mut session, _) = start_session(&[SUBAGENT_PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();

        assert!(session.allow("r5").await.is_ok());
    }

    #[tokio::test]
    async fn a_subagent_unsupported_request_is_refused() {
        let (mut session, log) = start_session(&[
            r#"{"type":"control_request","request_id":"r6","parent_tool_use_id":"task-1","request":{"subtype":"hook_callback"}}"#,
        ]).await;

        session.next_output().await.unwrap();

        assert_eq!(written(&log)[0]["response"]["request_id"], "r6");
    }

    #[tokio::test]
    async fn pending_permissions_are_forgotten_when_the_prompt_completes() {
        let (mut session, _) = start_session(&[
            PERMISSION_REQUEST,
            r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#,
        ])
        .await;
        session.next_output().await.unwrap();
        session.next_output().await.unwrap();

        assert!(session.allow("r1").await.is_err());
    }

    #[tokio::test]
    async fn pending_permissions_are_forgotten_when_the_agent_ends() {
        let (mut session, _) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();
        session.next_output().await.unwrap();

        assert!(session.allow("r1").await.is_err());
    }

    #[tokio::test]
    async fn pending_permissions_are_forgotten_when_the_session_stops() {
        let (mut session, _) = start_session(&[PERMISSION_REQUEST]).await;
        session.next_output().await.unwrap();
        session.stop().await.unwrap();

        assert!(session.allow("r1").await.is_err());
    }

    #[tokio::test]
    async fn a_subagent_finishing_its_work_keeps_the_main_permissions_pending() {
        let (mut session, _) = start_session(&[
            PERMISSION_REQUEST,
            r#"{"type":"result","subtype":"success","is_error":false,"parent_tool_use_id":"task-1"}"#,
        ]).await;
        session.next_output().await.unwrap();
        session.next_output().await.unwrap();

        assert!(session.allow("r1").await.is_ok());
    }

    #[tokio::test]
    async fn a_subagent_session_start_does_not_replace_the_main_session() {
        let init = r#"{"type":"system","subtype":"init","session_id":"s1","model":"m"}"#;
        let (mut session, _) = start_session(&[
            init,
            r#"{"type":"system","subtype":"init","session_id":"sub","model":"m","parent_tool_use_id":"task-1"}"#,
            init,
        ]).await;
        session.next_output().await.unwrap();
        session.next_output().await.unwrap();

        assert_eq!(
            session.next_output().await.unwrap(),
            Some(SessionOutput::Events(vec![]))
        );
    }
}
