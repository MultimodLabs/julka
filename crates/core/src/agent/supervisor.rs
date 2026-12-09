use std::fmt;
use std::io;

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::agent::registry::SessionRegistry;
use crate::agent::{AgentEvent, AgentLaunch, AgentSession, SessionError, SessionOutput};
use crate::process::{AgentProcess, ProcessRunner};
use crate::providers::{DecodeError, Provider};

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
    pub change: SessionChange,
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
    Crashed {
        reason: String,
        error_output: Vec<String>,
    },
    Ended {
        error_output: Vec<String>,
    },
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
            Self::AlreadyRunning(_) | Self::Open { .. } => None,
        }
    }
}

pub struct Supervisor<R: ProcessRunner> {
    runner: R,
    sessions: SessionRegistry,
    updates: UnboundedSender<SessionUpdate>,
}

impl<R: ProcessRunner> Supervisor<R>
where
    R::Process: 'static,
{
    pub fn new(runner: R) -> (Self, UnboundedReceiver<SessionUpdate>) {
        let (updates, published) = unbounded_channel();
        let supervisor = Self {
            runner,
            sessions: SessionRegistry::default(),
            updates,
        };
        (supervisor, published)
    }

    pub async fn start<P>(
        &self,
        id: SessionId,
        provider: P,
        launch: &AgentLaunch,
    ) -> Result<(), StartError>
    where
        P: Provider + Send + 'static,
    {
        let received = self.sessions.reserve(id)?;
        let session = match AgentSession::start(provider, &self.runner, launch).await {
            Ok(session) => session,
            Err(error) => {
                self.sessions.release(id);
                return Err(StartError::Launch(error));
            }
        };
        let actor = SessionActor {
            id,
            session,
            sessions: self.sessions.clone(),
            updates: self.updates.clone(),
        };
        tokio::spawn(actor.run(received));
        Ok(())
    }

    pub fn order(&self, session: SessionId, order: SessionOrder) -> Result<(), UnknownSession> {
        self.sessions.order(session, order)
    }
}

impl<R: ProcessRunner> Drop for Supervisor<R> {
    fn drop(&mut self) {
        self.sessions.clear();
    }
}

enum Ending {
    Ended,
    Crashed(String),
}

struct SessionActor<P: Provider, A: AgentProcess> {
    id: SessionId,
    session: AgentSession<P, A>,
    sessions: SessionRegistry,
    updates: UnboundedSender<SessionUpdate>,
}

impl<P: Provider, A: AgentProcess> SessionActor<P, A> {
    async fn run(mut self, mut orders: UnboundedReceiver<SessionOrder>) {
        let ending = loop {
            let step = tokio::select! {
                biased;
                line = self.session.wait_for_line() => self.report(line).await,
                order = orders.recv() => self.obey(order).await,
            };
            if let Some(ending) = step {
                break ending;
            }
        };
        self.finish(ending, orders).await;
    }

    async fn finish(mut self, ending: Ending, mut orders: UnboundedReceiver<SessionOrder>) {
        let stopped = self.session.stop().await;
        let error_output = self.session.error_output();
        let change = match (ending, stopped) {
            (Ending::Ended, Ok(())) => SessionChange::Ended { error_output },
            (Ending::Ended, Err(error)) => SessionChange::Crashed {
                reason: error.to_string(),
                error_output,
            },
            (Ending::Crashed(reason), _) => SessionChange::Crashed {
                reason,
                error_output,
            },
        };
        self.publish(change);
        orders.close();
        std::iter::from_fn(|| orders.try_recv().ok()).for_each(|order| {
            self.publish(SessionChange::OrderFailed {
                order,
                reason: "the session has ended".into(),
            })
        });
        self.sessions.release(self.id);
    }

    async fn obey(&mut self, order: Option<SessionOrder>) -> Option<Ending> {
        let Some(order) = order else {
            return Some(Ending::Ended);
        };
        if let Err(reason) = self.carry_out(order.clone()).await {
            self.publish(SessionChange::OrderFailed { order, reason });
        }
        None
    }

    async fn carry_out(&mut self, order: SessionOrder) -> Result<(), String> {
        let done = match order {
            SessionOrder::SendPrompt { text } => {
                self.session.send_prompt(&text).await.map_err(Into::into)
            }
            SessionOrder::Allow { request_id } => self.session.allow(&request_id).await,
            SessionOrder::Deny {
                request_id,
                message,
            } => self.session.deny(&request_id, &message).await,
            SessionOrder::Stop => self.session.stop().await.map_err(Into::into),
        };
        done.map_err(|error: SessionError| error.to_string())
    }

    async fn report(&mut self, line: io::Result<Option<String>>) -> Option<Ending> {
        let output = match line {
            Ok(line) => self.session.handle_line(line).await,
            Err(error) => Err(error),
        };
        match output {
            Ok(Some(SessionOutput::Events(events))) => {
                events
                    .into_iter()
                    .for_each(|event| self.publish(SessionChange::Agent { event }));
                None
            }
            Ok(Some(SessionOutput::Unreadable(error))) => {
                self.publish(SessionChange::Unreadable { error });
                None
            }
            Ok(None) => Some(Ending::Ended),
            Err(error) => Some(Ending::Crashed(error.to_string())),
        }
    }

    fn publish(&self, change: SessionChange) {
        let update = SessionUpdate {
            session: self.id,
            change,
        };
        let _nobody_listening = self.updates.send(update);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use tokio::time::timeout;

    use super::*;
    use crate::agent::AgentState;
    use crate::process::{AgentProcess, CommandSpec};
    use crate::providers::claude::ClaudeProvider;

    #[derive(Default)]
    struct AgentLog {
        launched: Option<CommandSpec>,
        written: Vec<String>,
        stopped: bool,
        writes_fail: bool,
        stop_fails: bool,
        stop_delay: Duration,
    }

    struct FakeAgent {
        output: UnboundedSender<io::Result<String>>,
        log: Arc<Mutex<AgentLog>>,
    }

    impl FakeAgent {
        fn says(&self, line: &str) {
            self.output.send(Ok(line.to_owned())).unwrap();
        }

        fn breaks(&self) {
            self.output
                .send(Err(io::Error::other("pipe broke")))
                .unwrap();
        }

        fn written(&self) -> Vec<Value> {
            self.log
                .lock()
                .unwrap()
                .written
                .iter()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        }

        fn stopped(&self) -> bool {
            self.log.lock().unwrap().stopped
        }
    }

    struct FakeProcess {
        output: UnboundedReceiver<io::Result<String>>,
        log: Arc<Mutex<AgentLog>>,
    }

    impl AgentProcess for FakeProcess {
        async fn read_line(&mut self) -> io::Result<Option<String>> {
            self.output.recv().await.transpose()
        }

        async fn write_line(&mut self, line: &str) -> io::Result<()> {
            let mut log = self.log.lock().unwrap();
            if log.writes_fail {
                return Err(io::Error::other("input closed"));
            }
            log.written.push(line.to_owned());
            Ok(())
        }

        fn error_output(&self) -> Vec<String> {
            vec!["Not logged in".into()]
        }

        async fn stop(&mut self) -> io::Result<()> {
            let (delay, fails) = {
                let mut log = self.log.lock().unwrap();
                log.stopped = true;
                (log.stop_delay, log.stop_fails)
            };
            self.output.close();
            tokio::time::sleep(delay).await;
            if fails {
                return Err(io::Error::other("cannot stop"));
            }
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeRunner {
        ready: Mutex<VecDeque<FakeProcess>>,
    }

    impl FakeRunner {
        fn prepare(&self) -> FakeAgent {
            let (output, received) = unbounded_channel();
            let log = Arc::new(Mutex::new(AgentLog::default()));
            self.ready.lock().unwrap().push_back(FakeProcess {
                output: received,
                log: log.clone(),
            });
            FakeAgent { output, log }
        }
    }

    impl ProcessRunner for Arc<FakeRunner> {
        type Process = FakeProcess;

        async fn start(&self, command: &CommandSpec) -> io::Result<FakeProcess> {
            tokio::task::yield_now().await;
            let process = self.ready.lock().unwrap().pop_front();
            let process = process.ok_or_else(|| io::Error::other("claude not found"))?;
            process.log.lock().unwrap().launched = Some(command.clone());
            Ok(process)
        }
    }

    struct Bench {
        runner: Arc<FakeRunner>,
        supervisor: Supervisor<Arc<FakeRunner>>,
        updates: UnboundedReceiver<SessionUpdate>,
        started: std::cell::Cell<u32>,
    }

    impl Bench {
        fn new() -> Self {
            let runner = Arc::new(FakeRunner::default());
            let (supervisor, updates) = Supervisor::new(runner.clone());
            Self {
                runner,
                supervisor,
                updates,
                started: std::cell::Cell::new(0),
            }
        }

        async fn start(&self) -> (SessionId, FakeAgent) {
            let agent = self.runner.prepare();
            self.started.set(self.started.get() + 1);
            let session = SessionId(self.started.get());
            self.launch(session).await.unwrap();
            (session, agent)
        }

        async fn launch(&self, session: SessionId) -> Result<(), StartError> {
            self.supervisor
                .start(
                    session,
                    ClaudeProvider::default(),
                    &AgentLaunch::in_dir("/repo"),
                )
                .await
        }

        async fn next_update(&mut self) -> SessionUpdate {
            timeout(Duration::from_secs(1), self.updates.recv())
                .await
                .expect("no update arrived")
                .expect("the supervisor is gone")
        }

        async fn next_change(&mut self) -> SessionChange {
            self.next_update().await.change
        }
    }

    async fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !condition() {
            assert!(Instant::now() < deadline, "condition never became true");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    const PERMISSION_REQUEST: &str = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"touch a"}}}"#;
    const WORKING: &str =
        r#"{"type":"system","subtype":"session_state_changed","state":"running"}"#;

    #[tokio::test]
    async fn starting_a_session_launches_the_agent_in_its_directory() {
        let bench = Bench::new();

        let (_, agent) = bench.start().await;

        let launched = agent.log.lock().unwrap().launched.clone().unwrap();
        assert_eq!(launched.cwd, std::path::PathBuf::from("/repo"));
    }

    #[tokio::test]
    async fn a_session_that_cannot_launch_is_an_error() {
        let bench = Bench::new();

        let started = bench.launch(SessionId(1)).await;

        assert!(matches!(started, Err(StartError::Launch(_))));
    }

    #[tokio::test]
    async fn a_session_id_already_running_cannot_start_again() {
        let bench = Bench::new();
        let (session, _agent) = bench.start().await;
        let _second_agent = bench.runner.prepare();

        assert!(matches!(
            bench.launch(session).await,
            Err(StartError::AlreadyRunning(id)) if id == session
        ));
    }

    #[tokio::test]
    async fn the_same_id_started_twice_at_once_runs_only_one_session() {
        let bench = Bench::new();
        let _first_agent = bench.runner.prepare();
        let _second_agent = bench.runner.prepare();

        let (first, second) = tokio::join!(bench.launch(SessionId(1)), bench.launch(SessionId(1)));

        assert!(first.is_ok());
        assert!(matches!(second, Err(StartError::AlreadyRunning(_))));
    }

    #[tokio::test]
    async fn a_session_that_failed_to_launch_frees_its_id() {
        let bench = Bench::new();
        bench.launch(SessionId(1)).await.unwrap_err();
        let _agent = bench.runner.prepare();

        assert!(bench.launch(SessionId(1)).await.is_ok());
    }

    #[test]
    fn start_errors_explain_themselves() {
        let launch = StartError::Launch(io::Error::other("claude not found"));

        assert_eq!(
            StartError::AlreadyRunning(SessionId(3)).to_string(),
            "session 3 is already running"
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

    #[tokio::test]
    async fn agent_events_are_published_with_their_session() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;

        agent.says(WORKING);

        assert_eq!(
            bench.next_update().await,
            SessionUpdate {
                session,
                change: SessionChange::Agent {
                    event: AgentEvent::StateChanged {
                        state: AgentState::Working
                    }
                },
            }
        );
    }

    #[tokio::test]
    async fn each_session_is_published_under_its_own_id() {
        let mut bench = Bench::new();
        let (_first, _first_agent) = bench.start().await;
        let (second, second_agent) = bench.start().await;

        second_agent.says(WORKING);

        assert_eq!(bench.next_update().await.session, second);
    }

    #[tokio::test]
    async fn a_prompt_reaches_the_agent() {
        let bench = Bench::new();
        let (session, agent) = bench.start().await;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::SendPrompt {
                    text: "hello".into(),
                },
            )
            .unwrap();

        wait_until(|| !agent.written().is_empty()).await;
        assert_eq!(agent.written()[0]["message"]["content"], json!("hello"));
    }

    #[tokio::test]
    async fn a_permission_can_be_allowed_while_the_agent_waits() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        agent.says(PERMISSION_REQUEST);
        bench.next_change().await;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::Allow {
                    request_id: "r1".into(),
                },
            )
            .unwrap();

        wait_until(|| !agent.written().is_empty()).await;
        assert_eq!(
            agent.written()[0]["response"]["response"]["behavior"],
            json!("allow")
        );
    }

    #[tokio::test]
    async fn a_permission_can_be_denied() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        agent.says(PERMISSION_REQUEST);
        bench.next_change().await;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::Deny {
                    request_id: "r1".into(),
                    message: "not now".into(),
                },
            )
            .unwrap();

        wait_until(|| !agent.written().is_empty()).await;
        assert_eq!(
            agent.written()[0]["response"]["response"]["message"],
            json!("not now")
        );
    }

    #[tokio::test]
    async fn an_order_the_session_cannot_carry_out_is_reported() {
        let mut bench = Bench::new();
        let (session, _agent) = bench.start().await;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::Allow {
                    request_id: "missing".into(),
                },
            )
            .unwrap();

        assert_eq!(
            bench.next_change().await,
            SessionChange::OrderFailed {
                order: SessionOrder::Allow {
                    request_id: "missing".into()
                },
                reason: "no pending request with id `missing`".into()
            }
        );
    }

    #[tokio::test]
    async fn a_prompt_the_agent_cannot_receive_is_reported() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        agent.log.lock().unwrap().writes_fail = true;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::SendPrompt {
                    text: "hello".into(),
                },
            )
            .unwrap();

        assert_eq!(
            bench.next_change().await,
            SessionChange::OrderFailed {
                order: SessionOrder::SendPrompt {
                    text: "hello".into()
                },
                reason: "agent process error: input closed".into()
            }
        );
    }

    #[tokio::test]
    async fn an_unreadable_line_is_published() {
        let mut bench = Bench::new();
        let (_, agent) = bench.start().await;

        agent.says("not json");

        assert!(matches!(
            bench.next_change().await,
            SessionChange::Unreadable { .. }
        ));
    }

    #[tokio::test]
    async fn an_agent_that_ends_publishes_why() {
        let mut bench = Bench::new();
        let (_, agent) = bench.start().await;

        drop(agent);

        assert_eq!(
            bench.next_change().await,
            SessionChange::Ended {
                error_output: vec!["Not logged in".into()]
            }
        );
    }

    #[tokio::test]
    async fn an_ended_session_takes_no_more_orders() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        drop(agent);
        bench.next_change().await;

        assert_eq!(
            bench.supervisor.order(session, SessionOrder::Stop),
            Err(UnknownSession(session))
        );
        assert_eq!(
            bench.supervisor.order(session, SessionOrder::Stop),
            Err(UnknownSession(session))
        );
    }

    #[tokio::test]
    async fn an_order_sent_as_the_agent_ends_is_reported() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        let log = agent.log.clone();
        log.lock().unwrap().stop_delay = Duration::from_millis(100);
        drop(agent);
        wait_until(|| log.lock().unwrap().stopped).await;

        bench
            .supervisor
            .order(
                session,
                SessionOrder::SendPrompt {
                    text: "too late".into(),
                },
            )
            .unwrap();

        assert!(matches!(
            bench.next_change().await,
            SessionChange::Ended { .. }
        ));
        assert_eq!(
            bench.next_change().await,
            SessionChange::OrderFailed {
                order: SessionOrder::SendPrompt {
                    text: "too late".into()
                },
                reason: "the session has ended".into()
            }
        );
    }

    #[tokio::test]
    async fn output_already_received_is_applied_before_an_order() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        agent.says(PERMISSION_REQUEST);
        agent.says(r#"{"type":"control_cancel_request","request_id":"r1"}"#);

        bench
            .supervisor
            .order(
                session,
                SessionOrder::Allow {
                    request_id: "r1".into(),
                },
            )
            .unwrap();
        bench.next_change().await;
        bench.next_change().await;

        assert!(matches!(
            bench.next_change().await,
            SessionChange::OrderFailed { .. }
        ));
        assert!(agent.written().is_empty());
    }

    #[tokio::test]
    async fn a_finished_session_publishes_everything_before_its_id_is_free() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        drop(agent);
        bench.next_change().await;
        let _next_agent = bench.runner.prepare();

        assert!(bench.launch(session).await.is_ok());
    }

    #[tokio::test]
    async fn an_agent_that_ends_but_cannot_be_stopped_crashes() {
        let mut bench = Bench::new();
        let (_, agent) = bench.start().await;
        agent.log.lock().unwrap().stop_fails = true;

        drop(agent);

        assert_eq!(
            bench.next_change().await,
            SessionChange::Crashed {
                reason: "cannot stop".into(),
                error_output: vec!["Not logged in".into()]
            }
        );
    }

    #[tokio::test]
    async fn an_agent_that_ends_on_its_own_is_stopped_cleanly() {
        let mut bench = Bench::new();
        let (_, agent) = bench.start().await;
        let log = agent.log.clone();

        drop(agent);
        bench.next_change().await;

        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn stopping_a_session_stops_its_agent_and_ends_it() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;

        bench.supervisor.order(session, SessionOrder::Stop).unwrap();

        assert!(matches!(
            bench.next_change().await,
            SessionChange::Ended { .. }
        ));
        assert!(agent.stopped());
    }

    #[tokio::test]
    async fn an_agent_that_cannot_be_stopped_is_reported() {
        let mut bench = Bench::new();
        let (session, agent) = bench.start().await;
        agent.log.lock().unwrap().stop_fails = true;

        bench.supervisor.order(session, SessionOrder::Stop).unwrap();

        assert_eq!(
            bench.next_change().await,
            SessionChange::OrderFailed {
                order: SessionOrder::Stop,
                reason: "agent process error: cannot stop".into()
            }
        );
    }

    #[tokio::test]
    async fn a_broken_agent_output_crashes_the_session() {
        let mut bench = Bench::new();
        let (_, agent) = bench.start().await;

        agent.breaks();

        assert_eq!(
            bench.next_change().await,
            SessionChange::Crashed {
                reason: "pipe broke".into(),
                error_output: vec!["Not logged in".into()]
            }
        );
        wait_until(|| agent.stopped()).await;
    }

    #[tokio::test]
    async fn dropping_the_supervisor_stops_every_agent() {
        let bench = Bench::new();
        let (_, first) = bench.start().await;
        let (_, second) = bench.start().await;

        drop(bench.supervisor);

        wait_until(|| first.stopped() && second.stopped()).await;
    }

    #[tokio::test]
    async fn dropping_the_supervisor_ends_its_sessions() {
        let bench = Bench::new();
        let (session, _agent) = bench.start().await;
        let Bench {
            supervisor,
            mut updates,
            ..
        } = bench;

        drop(supervisor);

        assert_eq!(
            timeout(Duration::from_secs(1), updates.recv())
                .await
                .unwrap()
                .unwrap(),
            SessionUpdate {
                session,
                change: SessionChange::Ended {
                    error_output: vec!["Not logged in".into()]
                },
            }
        );
    }

    #[test]
    fn an_unknown_session_explains_itself() {
        assert_eq!(
            UnknownSession(SessionId(7)).to_string(),
            "no running session with id 7"
        );
    }
}
