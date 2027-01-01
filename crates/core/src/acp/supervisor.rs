use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::acp::listing::list_sessions;
use crate::acp::session::SessionActor;
use crate::acp::{AgentLauncher, ListError, SessionSetup};
use crate::agent::registry::{Place, SessionRegistry};
use crate::agent::{
    ConversationLog, PastSession, RunningSession, SessionId, SessionOrder, SessionUpdate,
    StartError, UnknownSession,
};
use crate::process::CommandSpec;

const DEFAULT_OPEN_TIMEOUT: Duration = Duration::from_secs(180);
const DEFAULT_LIMIT: usize = 3;

pub struct Supervisor<L: AgentLauncher> {
    launcher: L,
    conversations: Arc<dyn ConversationLog>,
    sessions: SessionRegistry,
    updates: UnboundedSender<SessionUpdate>,
    open_timeout: Duration,
    limit: usize,
}

impl<L: AgentLauncher> Supervisor<L> {
    pub fn new(
        launcher: L,
        conversations: Arc<dyn ConversationLog>,
    ) -> (Self, UnboundedReceiver<SessionUpdate>) {
        let (updates, published) = unbounded_channel();
        let supervisor = Self {
            launcher,
            conversations,
            sessions: SessionRegistry::default(),
            updates,
            open_timeout: DEFAULT_OPEN_TIMEOUT,
            limit: DEFAULT_LIMIT,
        };
        (supervisor, published)
    }

    pub fn with_open_timeout(mut self, open_timeout: Duration) -> Self {
        self.open_timeout = open_timeout;
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    pub async fn start(
        &self,
        id: SessionId,
        command: &CommandSpec,
        setup: SessionSetup,
    ) -> Result<(), StartError> {
        let place = Place {
            project: setup.project.clone(),
            working_dir: setup.cwd.clone(),
            resumed: setup.resume.clone(),
            owner: setup.owner,
        };
        let orders = self.sessions.reserve(id, place, self.limit)?;
        let (transport, handle) = match self.launcher.launch(command).await {
            Ok(launched) => launched,
            Err(error) => {
                self.sessions.release(id);
                return Err(StartError::Launch(error));
            }
        };
        let (opened, open_result) = oneshot::channel();
        let actor = SessionActor {
            id,
            handle,
            conversations: self.conversations.clone(),
            sessions: self.sessions.clone(),
            updates: self.updates.clone(),
            open_timeout: self.open_timeout,
        };
        tokio::spawn(actor.run(transport, setup, orders, opened));
        open_result.await.unwrap_or_else(|_| {
            self.sessions.release(id);
            Err(StartError::Open {
                reason: "the session stopped before it opened".into(),
                error_output: vec![],
            })
        })
    }

    pub async fn list_sessions(
        &self,
        command: &CommandSpec,
        folders: &[PathBuf],
    ) -> Result<Vec<PastSession>, ListError> {
        list_sessions(&self.launcher, command, folders, self.open_timeout).await
    }

    pub fn order(&self, session: SessionId, order: SessionOrder) -> Result<(), UnknownSession> {
        self.sessions.order(session, order)
    }

    pub fn running(&self) -> Vec<RunningSession> {
        self.sessions.running()
    }

    pub fn warm_up(&self, command: &CommandSpec) {
        self.launcher.warm_up(command);
    }

    pub async fn shutdown(&self, grace: Duration) -> bool {
        self.sessions.close();
        let stopping = async { tokio::join!(self.launcher.retire(), self.sessions.until_empty()) };
        tokio::time::timeout(grace, stopping).await.is_ok()
    }
}

impl<L: AgentLauncher> Drop for Supervisor<L> {
    fn drop(&mut self) {
        self.sessions.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use agent_client_protocol::v1::schema::{
        RequestPermissionOutcome, SelectedPermissionOutcome, StopReason,
    };
    use serde_json::{Value, json};
    use tokio::sync::mpsc::UnboundedReceiver;
    use tokio::time::timeout;

    use super::*;
    use crate::acp::fake::{FakeAgent, FakeLauncher, HandleLog, Seen, Step, options};
    use crate::acp::{PlainDialect, WarmLauncher};
    use crate::agent::UserPrompt;
    use crate::agent::{
        AgentEvent, AgentState, ConversationKind, ConversationLog, FailureReason, Owner,
        PromptOutcome, RecordError, RunningSession, SessionChange, TaskId,
    };
    use crate::testing::wait_until;

    const WAIT: Duration = Duration::from_secs(2);

    struct Bench {
        launcher: Arc<FakeLauncher>,
        journal: Arc<Journal>,
        supervisor: Supervisor<Arc<FakeLauncher>>,
        updates: UnboundedReceiver<SessionUpdate>,
    }

    type Recorded = (Owner, String, PathBuf);

    #[derive(Default)]
    struct Journal {
        recorded: Mutex<Vec<Recorded>>,
        failure: Mutex<Option<String>>,
    }

    impl Journal {
        fn recorded(&self) -> Vec<Recorded> {
            self.recorded.lock().unwrap().clone()
        }
    }

    impl ConversationLog for Journal {
        fn record(
            &self,
            owner: Owner,
            agent_conversation_id: &str,
            working_dir: &std::path::Path,
        ) -> Result<(), RecordError> {
            if let Some(failure) = self.failure.lock().unwrap().clone() {
                return Err(failure.into());
            }
            self.recorded.lock().unwrap().push((
                owner,
                agent_conversation_id.to_string(),
                working_dir.to_path_buf(),
            ));
            Ok(())
        }
    }

    const FIX_THE_CART: Owner = Owner {
        task: TaskId(7),
        kind: ConversationKind::Build,
    };

    fn for_the_cart() -> SessionSetup {
        SessionSetup {
            owner: Some(FIX_THE_CART),
            ..setup()
        }
    }

    fn command() -> CommandSpec {
        CommandSpec {
            program: "claude-agent-acp".into(),
            args: vec![],
            env: vec![],
            cwd: "/repo".into(),
        }
    }

    fn setup() -> SessionSetup {
        SessionSetup {
            project: "/repo".into(),
            cwd: "/repo".into(),
            resume: None,
            mode: None,
            model: None,
            meta: None,
            dialect: Arc::new(PlainDialect),
            owner: None,
        }
    }

    fn agent_says(event: AgentEvent) -> SessionChange {
        SessionChange::Agent { event }
    }

    fn state(state: AgentState) -> SessionChange {
        agent_says(AgentEvent::StateChanged { state })
    }

    fn text(text: &str) -> Step {
        Step::Say(
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
        )
    }

    fn selected(id: &str) -> Seen {
        Seen::Answer(RequestPermissionOutcome::Selected(
            SelectedPermissionOutcome::new(id.to_owned()),
        ))
    }

    fn prompt(text: &str) -> SessionOrder {
        SessionOrder::SendPrompt { text: text.into() }
    }

    const SESSION: SessionId = SessionId(1);

    impl Bench {
        fn new() -> Self {
            Self::with_open_timeout(WAIT)
        }

        fn with_open_timeout(open_timeout: Duration) -> Self {
            let launcher = Arc::new(FakeLauncher::default());
            let journal = Arc::new(Journal::default());
            let (supervisor, updates) = Supervisor::new(launcher.clone(), journal.clone());
            let supervisor = supervisor.with_open_timeout(open_timeout);
            Self {
                launcher,
                journal,
                supervisor,
                updates,
            }
        }

        async fn start(&mut self, agent: &FakeAgent) -> Arc<Mutex<HandleLog>> {
            let log = self.launcher.prepare(agent.clone());
            self.supervisor
                .start(SESSION, &command(), setup())
                .await
                .unwrap();
            assert_eq!(self.next().await, agent_says(agent.started_event()));
            assert_eq!(self.next().await, state(AgentState::Idle));
            log
        }

        fn order(&self, order: SessionOrder) {
            self.supervisor.order(SESSION, order).unwrap();
        }

        async fn next(&mut self) -> SessionChange {
            let update = timeout(WAIT, self.updates.recv()).await.unwrap().unwrap();
            assert_eq!(update.session, SESSION);
            update.change
        }

        async fn next_permission_request(&mut self) -> String {
            loop {
                if let SessionChange::Agent {
                    event: AgentEvent::PermissionRequested { request_id, .. },
                } = self.next().await
                {
                    return request_id;
                }
            }
        }
    }

    #[tokio::test]
    async fn starting_a_session_opens_it_in_the_project() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();

        let log = bench.start(&agent).await;

        assert_eq!(log.lock().unwrap().launched, Some(command()));
        assert_eq!(agent.seen(), [Seen::NewSession("/repo".into())]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resumed_session_opens_once_its_history_is_published() {
        let mut bench = Bench::new();
        let said: Vec<String> = (0..500).map(|line| format!("line {line}")).collect();
        let agent = FakeAgent::remembering(
            said.iter()
                .map(|line| json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": line}}))
                .collect(),
        );
        bench.launcher.prepare(agent);
        let resumed = SessionSetup {
            resume: Some("s-old".into()),
            ..setup()
        };

        bench
            .supervisor
            .start(SESSION, &command(), resumed)
            .await
            .unwrap();

        let published: Vec<SessionChange> = std::iter::from_fn(|| bench.updates.try_recv().ok())
            .map(|update| update.change)
            .collect();
        let history: Vec<SessionChange> = said
            .into_iter()
            .map(|text| agent_says(AgentEvent::from(UserPrompt::plain(text))))
            .collect();
        assert_eq!(published[2..], history);
    }

    fn said(lines: &[&str]) -> Vec<Value> {
        lines
            .iter()
            .map(|line| json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": line}}))
            .collect()
    }

    fn history_of(lines: &[&str]) -> Vec<SessionChange> {
        lines
            .iter()
            .map(|line| agent_says(AgentEvent::from(UserPrompt::plain(*line))))
            .collect()
    }

    fn resumed() -> SessionSetup {
        SessionSetup {
            resume: Some("s-old".into()),
            ..setup()
        }
    }

    fn published(bench: &mut Bench) -> Vec<SessionChange> {
        std::iter::from_fn(|| bench.updates.try_recv().ok())
            .map(|update| update.change)
            .collect()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_agent_that_reads_history_resumes_the_session_without_replaying_it() {
        let mut bench = Bench::new();
        let agent = FakeAgent::reading(said(&["fix the build", "and the tests"]));
        bench.launcher.prepare(agent.clone());

        bench
            .supervisor
            .start(SESSION, &command(), resumed())
            .await
            .unwrap();

        assert_eq!(
            agent.seen(),
            [Seen::Read("s-old".into()), Seen::Resume("s-old".into())]
        );
        let published = published(&mut bench);
        assert_eq!(
            published[..2],
            history_of(&["fix the build", "and the tests"])
        );
        assert!(matches!(
            &published[2],
            SessionChange::Agent { event: AgentEvent::SessionStarted { session_id, .. } } if session_id == "s-old"
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_history_shows_before_the_agent_has_resumed() {
        let mut bench = Bench::new();
        let agent = FakeAgent::reading(said(&["fix the build"])).holding_resume();
        bench.launcher.prepare(agent.clone());

        let command = command();
        let starting = bench.supervisor.start(SESSION, &command, resumed());
        let watching = async {
            let first = timeout(WAIT, bench.updates.recv()).await.unwrap().unwrap();
            agent.finishes_resuming();
            first.change
        };
        let (started, first) = tokio::join!(starting, watching);

        started.unwrap();
        assert_eq!([first], history_of(&["fix the build"])[..]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_history_that_cannot_be_read_is_replayed_instead() {
        let mut bench = Bench::new();
        let agent = FakeAgent::failing_to_read(said(&["fix the build"]));
        bench.launcher.prepare(agent.clone());

        bench
            .supervisor
            .start(SESSION, &command(), resumed())
            .await
            .unwrap();

        assert_eq!(
            agent.seen(),
            [Seen::Read("s-old".into()), Seen::Load("s-old".into())]
        );
        assert_eq!(published(&mut bench)[2..], history_of(&["fix the build"]));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_session_that_cannot_resume_is_loaded_without_showing_its_history_twice() {
        let mut bench = Bench::new();
        let agent = FakeAgent::refusing_resume(said(&["fix the build"]));
        bench.launcher.prepare(agent.clone());

        bench
            .supervisor
            .start(SESSION, &command(), resumed())
            .await
            .unwrap();

        assert_eq!(
            agent.seen(),
            [
                Seen::Read("s-old".into()),
                Seen::Resume("s-old".into()),
                Seen::Load("s-old".into())
            ]
        );
        let published = published(&mut bench);
        assert_eq!(published[..1], history_of(&["fix the build"]));
        assert_eq!(published.len(), 3);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_session_that_can_neither_resume_nor_load_does_not_open() {
        let bench = Bench::new();
        bench
            .launcher
            .prepare(FakeAgent::stuck_with(said(&["fix the build"])));

        let started = bench.supervisor.start(SESSION, &command(), resumed()).await;

        assert!(matches!(started, Err(StartError::Open { .. })));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_session_resumed_after_reading_its_history_keeps_talking() {
        let mut bench = Bench::new();
        let agent = FakeAgent::reading(said(&["fix the build"]));
        agent.plays(vec![text("done"), Step::End(StopReason::EndTurn)]);
        bench.launcher.prepare(agent.clone());
        bench
            .supervisor
            .start(SESSION, &command(), resumed())
            .await
            .unwrap();
        published(&mut bench);

        bench.order(prompt("and now?"));

        wait_until(|| agent.seen().contains(&Seen::Prompt("and now?".into()))).await;
        loop {
            if let SessionChange::Agent {
                event: AgentEvent::AssistantText { text },
            } = bench.next().await
            {
                assert_eq!(text, "done");
                break;
            }
        }
    }

    #[derive(Debug)]
    struct Marking;

    impl crate::acp::Dialect for Marking {
        fn read_prompt(&self, raw: &str) -> UserPrompt {
            UserPrompt {
                interrupted: true,
                ..UserPrompt::plain(raw)
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_history_is_read_with_the_dialect_of_the_session() {
        let mut bench = Bench::new();
        bench.launcher.prepare(FakeAgent::remembering(vec![
            json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "ok"}}),
        ]));
        let resumed = SessionSetup {
            resume: Some("s-old".into()),
            dialect: Arc::new(Marking),
            ..setup()
        };

        bench
            .supervisor
            .start(SESSION, &command(), resumed)
            .await
            .unwrap();

        let published: Vec<SessionChange> = std::iter::from_fn(|| bench.updates.try_recv().ok())
            .map(|update| update.change)
            .collect();
        assert_eq!(
            published[2..],
            [agent_says(AgentEvent::UserText {
                text: "ok".into(),
                interrupted: true,
                pastes: Vec::new()
            })]
        );
    }

    #[tokio::test]
    async fn shutting_down_stops_every_session_and_waits_for_them_to_end() {
        let mut bench = Bench::new();
        let first = bench.start(&FakeAgent::default()).await;
        let second = bench.launcher.prepare(FakeAgent::default());
        bench
            .supervisor
            .start(SessionId(2), &command(), setup())
            .await
            .unwrap();

        assert!(bench.supervisor.shutdown(WAIT).await);

        assert!(first.lock().unwrap().stopped);
        assert!(second.lock().unwrap().stopped);
        for session in [SESSION, SessionId(2)] {
            assert_eq!(
                bench.supervisor.order(session, SessionOrder::Stop),
                Err(UnknownSession(session))
            );
        }
    }

    #[tokio::test]
    async fn a_session_started_after_warming_up_uses_the_agent_started_ahead() {
        let launcher = Arc::new(FakeLauncher::default());
        let log = launcher.prepare(FakeAgent::default());
        let (supervisor, _updates) = Supervisor::new(
            WarmLauncher::in_dir(launcher.clone(), "/spare"),
            Arc::new(Journal::default()),
        );

        supervisor.warm_up(&command());
        wait_until(|| log.lock().unwrap().launched.is_some()).await;
        supervisor
            .start(SESSION, &command(), setup())
            .await
            .unwrap();

        assert_eq!(
            log.lock()
                .unwrap()
                .launched
                .as_ref()
                .map(|launched| launched.cwd.clone()),
            Some("/spare".into())
        );
    }

    #[tokio::test]
    async fn shutting_down_stops_the_agent_started_ahead() {
        let launcher = Arc::new(FakeLauncher::default());
        let log = launcher.prepare(FakeAgent::default());
        let (supervisor, _updates) = Supervisor::new(
            WarmLauncher::in_dir(launcher.clone(), "/spare"),
            Arc::new(Journal::default()),
        );
        supervisor.warm_up(&command());
        wait_until(|| log.lock().unwrap().launched.is_some()).await;

        assert!(supervisor.shutdown(WAIT).await);

        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn warming_up_a_launcher_that_keeps_nothing_ahead_leaves_its_agent_for_the_session() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();

        bench.supervisor.warm_up(&command());

        bench.start(&agent).await;
    }

    #[tokio::test]
    async fn shutting_down_stops_a_session_that_is_still_opening() {
        let bench = Bench::new();
        let log = bench.launcher.prepare(FakeAgent::silent());
        let supervisor = Arc::new(bench.supervisor);
        let starting = tokio::spawn({
            let supervisor = supervisor.clone();
            async move { supervisor.start(SESSION, &command(), setup()).await }
        });
        while !supervisor.sessions.contains(SESSION) {
            tokio::task::yield_now().await;
        }

        assert!(supervisor.shutdown(WAIT).await);

        assert!(matches!(
            starting.await.unwrap(),
            Err(StartError::Open { .. })
        ));
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn no_session_starts_once_shutting_down() {
        let bench = Bench::new();
        bench.supervisor.shutdown(WAIT).await;
        bench.launcher.prepare(FakeAgent::default());

        assert!(matches!(
            bench.supervisor.start(SESSION, &command(), setup()).await,
            Err(StartError::ShuttingDown)
        ));
    }

    #[tokio::test]
    async fn shutting_down_gives_up_on_a_session_that_does_not_end_in_time() {
        let mut bench = Bench::new();
        let log = bench.start(&FakeAgent::default()).await;
        log.lock().unwrap().stop_delay = Duration::from_secs(60);

        let waited = tokio::time::Instant::now();

        assert!(!bench.supervisor.shutdown(Duration::from_millis(50)).await);
        assert!(waited.elapsed() < WAIT);
    }

    #[tokio::test]
    async fn shutting_down_without_sessions_returns_at_once() {
        let bench = Bench::new();

        assert!(
            timeout(WAIT, bench.supervisor.shutdown(WAIT))
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn a_running_session_can_be_found_again_with_what_it_published() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        bench.start(&agent).await;

        assert_eq!(
            bench.supervisor.running(),
            vec![RunningSession {
                id: SESSION,
                project: "/repo".into(),
                working_dir: "/repo".into(),
                resumed: None,
                owner: None,
                changes: vec![agent_says(agent.started_event()), state(AgentState::Idle)],
                seq: 2,
            }]
        );
    }

    #[tokio::test]
    async fn starting_for_a_task_records_its_conversation() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());

        bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await
            .unwrap();

        assert_eq!(
            bench.journal.recorded(),
            [(FIX_THE_CART, "s1".to_string(), PathBuf::from("/repo"))]
        );
    }

    #[tokio::test]
    async fn a_conversation_that_cannot_be_recorded_is_never_announced() {
        let mut bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());
        *bench.journal.failure.lock().unwrap() = Some("disk full".into());

        let _refused = bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await;

        assert_eq!(published(&mut bench), []);
    }

    async fn start_agents(bench: &Bench, count: u32) {
        for id in 1..=count {
            bench.launcher.prepare(FakeAgent::default());
            bench
                .supervisor
                .start(SessionId(id), &command(), setup())
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn a_machine_runs_three_agents_at_most() {
        let bench = Bench::new();
        start_agents(&bench, 3).await;
        let log = bench.launcher.prepare(FakeAgent::default());

        let refused = bench
            .supervisor
            .start(SessionId(4), &command(), setup())
            .await;

        assert!(matches!(
            refused,
            Err(StartError::LimitReached { limit: 3 })
        ));
        assert_eq!(log.lock().unwrap().launched, None);
        assert_eq!(bench.supervisor.running().len(), 3);
    }

    #[tokio::test]
    async fn the_limit_of_agents_can_be_lowered() {
        let mut bench = Bench::new();
        bench.supervisor = bench.supervisor.with_limit(1);
        start_agents(&bench, 1).await;

        let refused = bench
            .supervisor
            .start(SessionId(2), &command(), setup())
            .await;

        assert!(matches!(
            refused,
            Err(StartError::LimitReached { limit: 1 })
        ));
    }

    #[tokio::test]
    async fn a_task_runs_one_agent_at_a_time() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());
        bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await
            .unwrap();
        let log = bench.launcher.prepare(FakeAgent::default());

        let refused = bench
            .supervisor
            .start(SessionId(2), &command(), for_the_cart())
            .await;

        assert!(matches!(refused, Err(StartError::TaskBusy(TaskId(7)))));
        assert_eq!(log.lock().unwrap().launched, None);
    }

    #[tokio::test]
    async fn a_busy_task_is_told_before_a_full_machine() {
        let mut bench = Bench::new();
        bench.supervisor = bench.supervisor.with_limit(1);
        bench.launcher.prepare(FakeAgent::default());
        bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await
            .unwrap();

        let refused = bench
            .supervisor
            .start(SessionId(2), &command(), for_the_cart())
            .await;

        assert!(matches!(refused, Err(StartError::TaskBusy(TaskId(7)))));
    }

    #[tokio::test]
    async fn a_session_started_for_no_task_records_nothing() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());

        bench
            .supervisor
            .start(SESSION, &command(), setup())
            .await
            .unwrap();

        assert_eq!(bench.journal.recorded(), []);
    }

    #[tokio::test]
    async fn a_running_session_tells_which_task_it_works_for() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());

        bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await
            .unwrap();

        let owners: Vec<Option<Owner>> = bench
            .supervisor
            .running()
            .into_iter()
            .map(|session| session.owner)
            .collect();
        assert_eq!(owners, [Some(FIX_THE_CART)]);
    }

    #[tokio::test]
    async fn a_conversation_that_cannot_be_recorded_stops_the_session() {
        let bench = Bench::new();
        let log = bench.launcher.prepare(FakeAgent::default());
        *bench.journal.failure.lock().unwrap() = Some("disk full".into());

        let started = bench
            .supervisor
            .start(SESSION, &command(), for_the_cart())
            .await;

        assert!(matches!(
            started,
            Err(StartError::Open { reason, .. })
                if reason == "the conversation could not be saved: disk full"
        ));
        assert!(log.lock().unwrap().stopped);
        assert!(bench.supervisor.running().is_empty());
    }

    #[tokio::test]
    async fn running_sessions_are_listed_by_id() {
        let bench = Bench::new();
        for id in [SessionId(9), SessionId(3)] {
            bench.launcher.prepare(FakeAgent::default());
            bench
                .supervisor
                .start(id, &command(), setup())
                .await
                .unwrap();
        }

        let ids: Vec<SessionId> = bench
            .supervisor
            .running()
            .into_iter()
            .map(|session| session.id)
            .collect();
        assert_eq!(ids, [SessionId(3), SessionId(9)]);
    }

    #[tokio::test]
    async fn every_update_of_a_session_is_numbered_in_order() {
        let mut bench = Bench::new();
        bench.launcher.prepare(FakeAgent::default());
        bench
            .supervisor
            .start(SESSION, &command(), setup())
            .await
            .unwrap();

        let first = bench.updates.recv().await.unwrap();
        let second = bench.updates.recv().await.unwrap();

        assert_eq!((first.seq, second.seq), (1, 2));
    }

    #[tokio::test]
    async fn an_ended_session_is_no_longer_running() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::default()).await;
        bench.order(SessionOrder::Stop);

        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));
        wait_until(|| bench.supervisor.running().is_empty()).await;
    }

    #[tokio::test]
    async fn what_the_user_asked_is_kept_for_whoever_finds_the_session_again() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![
            text("Do"),
            text("ne."),
            Step::End(StopReason::EndTurn),
        ]);
        bench.start(&agent).await;

        bench.order(prompt("fix the build"));
        for _ in 0..5 {
            bench.next().await;
        }
        let kept = bench.supervisor.running().remove(0);

        assert_eq!(
            kept.changes[2..],
            [
                SessionChange::Ordered {
                    order: prompt("fix the build")
                },
                state(AgentState::Working),
                agent_says(AgentEvent::AssistantText {
                    text: "Done.".into()
                }),
                agent_says(AgentEvent::PromptCompleted {
                    outcome: PromptOutcome::Completed,
                    cost_usd: None,
                }),
                state(AgentState::Idle),
            ]
        );
    }

    #[tokio::test]
    async fn a_prompt_reaches_the_agent_and_its_answer_is_published() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![text("Done."), Step::End(StopReason::EndTurn)]);
        bench.start(&agent).await;

        bench.order(prompt("fix the build"));

        assert_eq!(bench.next().await, state(AgentState::Working));
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::AssistantText {
                text: "Done.".into()
            })
        );
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: None,
            })
        );
        assert_eq!(bench.next().await, state(AgentState::Idle));
        assert!(agent.seen().contains(&Seen::Prompt("fix the build".into())));
    }

    #[tokio::test]
    async fn a_second_prompt_waits_for_the_agent_to_finish() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![]);
        bench.start(&agent).await;
        bench.order(prompt("first"));
        assert_eq!(bench.next().await, state(AgentState::Working));

        bench.order(prompt("second"));

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: prompt("second"),
                reason: "the agent is still working".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_turn_the_agent_fails_is_published_as_failed() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::Fail("overloaded")]);
        bench.start(&agent).await;

        bench.order(prompt("go"));

        assert_eq!(bench.next().await, state(AgentState::Working));
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Api,
                    message: Some("overloaded".into()),
                },
                cost_usd: None,
            })
        );
        assert_eq!(bench.next().await, state(AgentState::Idle));
    }

    #[tokio::test]
    async fn a_permission_can_be_allowed_while_the_agent_waits() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::Ask(options()), Step::End(StopReason::EndTurn)]);
        bench.start(&agent).await;
        bench.order(prompt("go"));

        let request_id = bench.next_permission_request().await;
        assert_eq!(bench.next().await, state(AgentState::WaitingForUser));
        bench.order(SessionOrder::Allow { request_id });

        assert_eq!(bench.next().await, state(AgentState::Working));
        wait_until(|| agent.seen().contains(&selected("yes"))).await;
    }

    #[tokio::test]
    async fn a_permission_can_be_denied() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::Ask(options()), Step::End(StopReason::EndTurn)]);
        bench.start(&agent).await;
        bench.order(prompt("go"));

        let request_id = bench.next_permission_request().await;
        bench.order(SessionOrder::Deny {
            request_id,
            message: "Denied from Julka".into(),
        });

        wait_until(|| agent.seen().contains(&selected("no"))).await;
    }

    #[tokio::test]
    async fn the_permission_request_shows_the_tool_and_its_input() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::Ask(options())]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        bench.next().await;

        let permission = bench.next().await;

        assert!(matches!(
            permission,
            SessionChange::Agent {
                event: AgentEvent::PermissionRequested {
                    tool_call_id,
                    tool_name,
                    input,
                    description,
                    ..
                },
            } if tool_call_id == Some("t1".into())
                && tool_name == Some("Bash".into())
                && input == json!({"command": "cargo test"})
                && description == Some("Run tests".into())
        ));
    }

    #[tokio::test]
    async fn a_permission_without_a_matching_choice_stays_pending() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        let only_always = options()
            .into_iter()
            .filter(|option| option.option_id.to_string() == "always")
            .collect();
        agent.plays(vec![Step::Ask(only_always)]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        let request_id = bench.next_permission_request().await;
        bench.next().await;
        let allow = SessionOrder::Allow {
            request_id: request_id.clone(),
        };

        bench.order(allow.clone());
        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: allow,
                reason: "the agent offers no matching choice for this request".into(),
            }
        );
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::RequestCancelled { request_id })
        );
    }

    #[tokio::test]
    async fn an_unknown_permission_cannot_be_answered() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::default()).await;
        let allow = SessionOrder::Allow {
            request_id: "nope".into(),
        };

        bench.order(allow.clone());

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: allow,
                reason: "no pending request with id nope".into(),
            }
        );
    }

    #[tokio::test]
    async fn permissions_still_pending_when_the_turn_ends_are_cancelled() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::Ask(options())]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        let request_id = bench.next_permission_request().await;
        bench.next().await;

        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::RequestCancelled { request_id })
        );
        wait_until(|| {
            agent
                .seen()
                .contains(&Seen::Answer(RequestPermissionOutcome::Cancelled))
        })
        .await;
    }

    #[tokio::test]
    async fn requests_julka_does_not_know_are_refused() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::AskSomethingElse]);
        bench.start(&agent).await;

        bench.order(prompt("go"));

        wait_until(|| {
            agent
                .seen()
                .iter()
                .any(|seen| matches!(seen, Seen::Refusal(_)))
        })
        .await;
    }

    #[tokio::test]
    async fn stopping_a_session_cancels_the_turn_and_stops_the_agent() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        let log = bench.start(&agent).await;

        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            SessionChange::Ended {
                error_output: vec!["Not logged in".into()]
            }
        );
        assert!(log.lock().unwrap().stopped);
        wait_until(|| agent.seen().contains(&Seen::Cancel)).await;
    }

    #[tokio::test]
    async fn a_session_that_ended_frees_its_id() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::default()).await;
        bench.order(SessionOrder::Stop);
        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));

        bench.start(&FakeAgent::default()).await;
    }

    #[tokio::test]
    async fn an_agent_that_quits_unasked_crashes_the_session_with_its_output() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        let log = bench.start(&agent).await;

        agent.quits();

        assert_eq!(
            bench.next().await,
            SessionChange::Crashed {
                reason: "the agent quit unexpectedly".into(),
                error_output: vec!["Not logged in".into()],
            }
        );
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn an_agent_that_cannot_be_stopped_crashes_the_session() {
        let mut bench = Bench::new();
        let log = bench.start(&FakeAgent::default()).await;
        log.lock().unwrap().stop_fails = true;

        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            SessionChange::Crashed {
                reason: "cannot stop".into(),
                error_output: vec!["Not logged in".into()],
            }
        );
    }

    #[tokio::test]
    async fn an_order_sent_as_the_session_ends_is_reported() {
        let mut bench = Bench::new();
        let log = bench.start(&FakeAgent::default()).await;
        log.lock().unwrap().stop_delay = Duration::from_millis(100);
        bench.order(SessionOrder::Stop);
        wait_until(|| log.lock().unwrap().stopped).await;

        bench.order(prompt("too late"));

        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));
        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: prompt("too late"),
                reason: "the session has ended".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_second_stop_sent_as_the_session_ends_is_not_an_error() {
        let mut bench = Bench::new();
        let log = bench.start(&FakeAgent::default()).await;
        log.lock().unwrap().stop_delay = Duration::from_millis(100);
        bench.order(SessionOrder::Stop);
        wait_until(|| log.lock().unwrap().stopped).await;

        bench.order(SessionOrder::Stop);

        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));
        assert!(
            timeout(Duration::from_millis(200), bench.updates.recv())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn dropping_the_supervisor_ends_its_sessions() {
        let mut bench = Bench::new();
        let log = bench.start(&FakeAgent::default()).await;

        drop(bench.supervisor);

        wait_until(|| log.lock().unwrap().stopped).await;
        assert!(matches!(
            timeout(WAIT, bench.updates.recv())
                .await
                .unwrap()
                .unwrap()
                .change,
            SessionChange::Ended { .. }
        ));
    }

    #[tokio::test]
    async fn an_agent_that_cannot_launch_is_an_error_and_frees_the_id() {
        let mut bench = Bench::new();

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(started, Err(StartError::Launch(_))));
        bench.start(&FakeAgent::default()).await;
    }

    #[tokio::test]
    async fn a_session_the_agent_cannot_open_is_an_error_with_its_output() {
        let mut bench = Bench::new();
        let log = bench.launcher.prepare(FakeAgent::refusing_sessions());

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(
            started,
            Err(StartError::Open { reason, error_output })
                if reason.starts_with("the agent could not open the session")
                    && error_output == ["Not logged in"]
        ));
        assert!(log.lock().unwrap().stopped);
        bench.start(&FakeAgent::default()).await;
    }

    #[tokio::test]
    async fn an_agent_that_never_answers_is_given_up() {
        let bench = Bench::with_open_timeout(Duration::from_millis(50));
        let log = bench.launcher.prepare(FakeAgent::silent());

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(
            started,
            Err(StartError::Open { reason, .. }) if reason == "the agent did not answer in time"
        ));
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn messages_julka_cannot_read_are_reported_and_skipped() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::SayGarbage, Step::Note, text("ok")]);
        bench.start(&agent).await;

        bench.order(prompt("go"));

        assert_eq!(bench.next().await, state(AgentState::Working));
        assert!(matches!(
            bench.next().await,
            SessionChange::Unreadable { error } if error.to_string().ends_with("in line: session/update")
        ));
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::AssistantText { text: "ok".into() })
        );
    }

    #[tokio::test]
    async fn stopping_during_a_turn_ends_the_turn_as_cancelled() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        assert_eq!(bench.next().await, state(AgentState::Working));

        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Cancelled,
                cost_usd: None,
            })
        );
        assert_eq!(bench.next().await, state(AgentState::Idle));
        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));
    }

    #[tokio::test]
    async fn the_agent_keeps_waiting_until_every_permission_is_answered() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![Step::AskTwice]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        let first = bench.next_permission_request().await;
        let second = bench.next_permission_request().await;
        assert_eq!(bench.next().await, state(AgentState::WaitingForUser));
        let unknown = SessionOrder::Allow {
            request_id: "nope".into(),
        };

        bench.order(SessionOrder::Allow { request_id: first });
        bench.order(unknown.clone());

        assert!(
            matches!(bench.next().await, SessionChange::OrderFailed { order, .. } if order == unknown)
        );
        bench.order(SessionOrder::Allow { request_id: second });
        assert_eq!(bench.next().await, state(AgentState::Working));
    }

    #[tokio::test]
    async fn orders_sent_while_a_session_fails_to_open_are_reported() {
        let mut bench = Bench::with_open_timeout(Duration::from_millis(100));
        bench.launcher.prepare(FakeAgent::silent());

        let command = command();
        let starting = bench.supervisor.start(SESSION, &command, setup());
        let ordering = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            bench.supervisor.order(SESSION, prompt("early"))
        };
        let (started, ordered) = tokio::join!(starting, ordering);

        assert!(started.is_err());
        assert_eq!(ordered, Ok(()));
        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: prompt("early"),
                reason: "the session did not open".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_session_that_stops_before_it_opens_is_an_error_and_frees_the_id() {
        let mut bench = Bench::new();
        let log = bench.launcher.prepare(FakeAgent::refusing_sessions());
        log.lock().unwrap().stop_panics = true;

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(
            started,
            Err(StartError::Open { reason, .. }) if reason == "the session stopped before it opened"
        ));
        bench.start(&FakeAgent::default()).await;
    }

    #[tokio::test]
    async fn an_agent_that_quits_during_a_turn_crashes_the_session() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default();
        agent.plays(vec![]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        assert_eq!(bench.next().await, state(AgentState::Working));

        agent.quits();

        assert!(matches!(bench.next().await, SessionChange::Crashed { .. }));
    }

    #[tokio::test]
    async fn a_broken_connection_crashes_the_session() {
        let mut bench = Bench::new();
        let agent = FakeAgent::default().breakable();
        let log = bench.start(&agent).await;

        agent.breaks_the_connection();

        assert!(matches!(bench.next().await, SessionChange::Crashed { .. }));
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn a_connection_broken_before_the_session_opens_is_an_error() {
        let bench = Bench::new();
        let agent = FakeAgent::silent().breakable();
        bench.launcher.prepare(agent.clone());
        agent.breaks_the_connection();

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(started, Err(StartError::Open { .. })));
    }

    #[tokio::test]
    async fn a_session_starts_with_the_models_its_agent_offers() {
        let mut bench = Bench::new();

        bench.start(&FakeAgent::offering_models()).await;
    }

    #[tokio::test]
    async fn choosing_a_model_tells_the_agent_and_publishes_it() {
        let mut bench = Bench::new();
        let agent = FakeAgent::offering_models();
        bench.start(&agent).await;

        bench.order(SessionOrder::ChooseModel {
            model: "haiku".into(),
        });

        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::ModelChanged {
                model: "haiku".into()
            })
        );
        assert!(agent.seen().contains(&Seen::Model("haiku".into())));
    }

    #[tokio::test]
    async fn a_model_cannot_be_chosen_while_the_agent_works() {
        let mut bench = Bench::new();
        let agent = FakeAgent::offering_models();
        agent.plays(vec![]);
        bench.start(&agent).await;
        bench.order(prompt("go"));
        assert_eq!(bench.next().await, state(AgentState::Working));
        let choose = SessionOrder::ChooseModel {
            model: "haiku".into(),
        };

        bench.order(choose.clone());

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose,
                reason: "the agent is still working".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_model_the_agent_does_not_confirm_is_reported() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;
        let choose = SessionOrder::ChooseModel {
            model: "unconfirmed".into(),
        };

        bench.order(choose.clone());

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose,
                reason: "the agent did not confirm the model".into(),
            }
        );
    }

    fn choose(model: &str) -> SessionOrder {
        SessionOrder::ChooseModel {
            model: model.into(),
        }
    }

    #[tokio::test]
    async fn a_prompt_waits_for_the_model_change_to_finish() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;

        bench.order(choose("slow"));
        bench.order(prompt("go"));

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: prompt("go"),
                reason: "the agent is changing its model".into(),
            }
        );
        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::ModelChanged {
                model: "slow".into()
            })
        );
    }

    #[tokio::test]
    async fn a_second_model_change_waits_for_the_first() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;

        bench.order(choose("slow"));
        bench.order(choose("haiku"));

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose("haiku"),
                reason: "the agent is changing its model".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_model_change_still_pending_when_the_session_ends_is_reported() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;

        bench.order(choose("slow"));
        bench.order(SessionOrder::Stop);

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose("slow"),
                reason: "the session has ended".into(),
            }
        );
        assert!(matches!(bench.next().await, SessionChange::Ended { .. }));
    }

    #[tokio::test]
    async fn a_model_the_agent_does_not_switch_to_is_reported_with_the_one_it_kept() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;

        bench.order(choose("stubborn"));

        assert_eq!(
            bench.next().await,
            agent_says(AgentEvent::ModelChanged {
                model: "opus".into()
            })
        );
        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose("stubborn"),
                reason: "the agent kept opus".into(),
            }
        );
    }

    #[tokio::test]
    async fn a_model_the_agent_refuses_is_reported() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::offering_models()).await;
        let choose = SessionOrder::ChooseModel {
            model: "gpt".into(),
        };

        bench.order(choose.clone());

        assert!(matches!(
            bench.next().await,
            SessionChange::OrderFailed { order, .. } if order == choose
        ));
    }

    #[tokio::test]
    async fn a_model_cannot_be_chosen_on_an_agent_that_offers_none() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::default()).await;
        let choose = SessionOrder::ChooseModel {
            model: "haiku".into(),
        };

        bench.order(choose.clone());

        assert_eq!(
            bench.next().await,
            SessionChange::OrderFailed {
                order: choose,
                reason: "this agent does not let Julka choose a model".into(),
            }
        );
    }

    fn past(id: &str, title: Option<&str>) -> PastSession {
        past_in("/repo", id, title)
    }

    fn past_in(cwd: &str, id: &str, title: Option<&str>) -> PastSession {
        PastSession {
            id: id.into(),
            cwd: cwd.into(),
            title: title.map(str::to_owned),
            updated_at: Some("2026-12-01T10:00:00Z".into()),
        }
    }

    fn worktree_past(cwd: &str, id: &str) -> PastSession {
        PastSession {
            updated_at: Some("2026-12-05T10:00:00Z".into()),
            ..past_in(cwd, id, None)
        }
    }

    fn repo() -> Vec<PathBuf> {
        vec!["/repo".into()]
    }

    #[tokio::test]
    async fn the_past_sessions_of_a_project_are_listed_page_after_page() {
        let bench = Bench::new();
        let agent = FakeAgent::listing_sessions();
        let log = bench.launcher.prepare(agent.clone());

        let sessions = bench
            .supervisor
            .list_sessions(&command(), &repo())
            .await
            .unwrap();

        assert_eq!(
            sessions,
            [
                past("s-new", Some("Fix the build")),
                past("s-old", None),
                past("s-oldest", Some("First steps")),
            ]
        );
        assert_eq!(
            agent.seen(),
            [
                Seen::List("/repo".into(), None),
                Seen::List("/repo".into(), Some("2".into())),
            ]
        );
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn the_past_sessions_of_several_folders_are_listed_with_one_agent() {
        let bench = Bench::new();
        let agent = FakeAgent::listing_sessions();
        bench.launcher.prepare(agent.clone());
        let folders: Vec<PathBuf> = vec!["/repo/worktrees/56064".into(), "/shop-review".into()];

        let sessions = bench
            .supervisor
            .list_sessions(&command(), &folders)
            .await
            .unwrap();

        assert_eq!(
            sessions,
            [
                worktree_past("/repo/worktrees/56064", "s-56064"),
                worktree_past("/shop-review", "s-shop-review"),
            ]
        );
    }

    #[tokio::test]
    async fn a_session_listed_for_several_folders_is_kept_once() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::listing_sessions());
        let folders: Vec<PathBuf> = vec!["/shop".into(), "/shop".into()];

        let sessions = bench
            .supervisor
            .list_sessions(&command(), &folders)
            .await
            .unwrap();

        assert_eq!(sessions, [worktree_past("/shop", "s-shop")]);
    }

    #[tokio::test]
    async fn the_past_sessions_of_several_folders_come_newest_first() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::listing_sessions());
        let folders: Vec<PathBuf> = vec!["/repo".into(), "/wt".into()];

        let sessions = bench
            .supervisor
            .list_sessions(&command(), &folders)
            .await
            .unwrap();

        assert_eq!(sessions[0], worktree_past("/wt", "s-wt"));
        assert_eq!(sessions.len(), 4);
    }

    #[tokio::test]
    async fn a_folder_the_agent_cannot_list_is_skipped() {
        let bench = Bench::with_open_timeout(Duration::from_millis(200));
        bench.launcher.prepare(FakeAgent::listing_sessions());
        let folders: Vec<PathBuf> = vec!["/shop".into(), "/broken".into(), "/slow".into()];

        let sessions = bench
            .supervisor
            .list_sessions(&command(), &folders)
            .await
            .unwrap();

        assert_eq!(sessions, [worktree_past("/shop", "s-shop")]);
    }

    #[tokio::test]
    async fn each_folder_has_its_own_answer_time() {
        let bench = Bench::with_open_timeout(Duration::from_millis(200));
        bench.launcher.prepare(FakeAgent::listing_sessions());
        let folders: Vec<PathBuf> = ["a", "b", "c", "d"]
            .map(|name| PathBuf::from("/lagging").join(name))
            .into();

        let listed = bench.supervisor.list_sessions(&command(), &folders).await;

        assert_eq!(listed.unwrap().len(), 4);
    }

    #[tokio::test]
    async fn an_agent_that_cannot_list_sessions_says_so() {
        let bench = Bench::new();
        let log = bench.launcher.prepare(FakeAgent::default());

        let listed = bench.supervisor.list_sessions(&command(), &repo()).await;

        assert!(matches!(listed, Err(ListError::CannotList)));
        assert!(log.lock().unwrap().stopped);
    }

    #[tokio::test]
    async fn an_agent_that_refuses_to_list_is_an_error() {
        let bench = Bench::new();
        bench.launcher.prepare(FakeAgent::refusing_to_list());

        let listed = bench.supervisor.list_sessions(&command(), &repo()).await;

        assert!(matches!(listed, Err(ListError::Agent(_))));
    }

    #[tokio::test]
    async fn an_agent_that_cannot_launch_lists_nothing() {
        let bench = Bench::new();

        let listed = bench.supervisor.list_sessions(&command(), &repo()).await;

        assert!(matches!(listed, Err(ListError::Launch(_))));
    }

    #[tokio::test]
    async fn an_agent_that_never_answers_the_listing_is_given_up() {
        let bench = Bench::with_open_timeout(Duration::from_millis(50));
        bench.launcher.prepare(FakeAgent::silent());

        let listed = bench.supervisor.list_sessions(&command(), &repo()).await;

        assert!(matches!(listed, Err(ListError::TimedOut)));
    }

    #[test]
    fn listing_errors_explain_themselves() {
        assert_eq!(
            ListError::Launch(std::io::Error::other("npx not found")).to_string(),
            "the agent could not start: npx not found"
        );
        assert_eq!(
            ListError::CannotList.to_string(),
            "this agent cannot list its sessions"
        );
        assert_eq!(
            ListError::TimedOut.to_string(),
            "the agent did not answer in time"
        );
        assert!(
            ListError::Agent(agent_client_protocol::Error::internal_error())
                .to_string()
                .starts_with("the agent could not list its sessions: ")
        );
    }

    #[tokio::test]
    async fn an_id_already_running_cannot_start_again() {
        let mut bench = Bench::new();
        bench.start(&FakeAgent::default()).await;

        let started = bench.supervisor.start(SESSION, &command(), setup()).await;

        assert!(matches!(started, Err(StartError::AlreadyRunning(SESSION))));
    }
}
