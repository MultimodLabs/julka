use std::fmt;

use crate::acp::{AgentLauncher, Supervisor};
use crate::agent::{
    AgentLaunch, ConversationKind, Owner, SessionId, SessionOrder, StartError, TaskId,
    UnknownSession,
};
use crate::prompts::first_prompt;
use crate::providers::AgentProfile;
use crate::tasks::{ConversationRepository, ProjectTask, Stage, TaskError, TaskRepository};

pub struct TaskRunner<'a, L: AgentLauncher> {
    pub tasks: &'a (dyn TaskRepository + Sync),
    pub conversations: &'a (dyn ConversationRepository + Sync),
    pub supervisor: &'a Supervisor<L>,
    pub agent: &'a (dyn AgentProfile + Sync),
}

impl<L: AgentLauncher> TaskRunner<'_, L> {
    pub async fn start(&self, session: SessionId, task: TaskId) -> Result<(), StartTaskError> {
        let ProjectTask { project, task } = self.tasks.find(task)?;
        if task.archived {
            return Err(StartTaskError::Archived(task.id));
        }
        let owner = Owner {
            task: task.id,
            kind: ConversationKind::Build,
        };
        let earlier = self
            .conversations
            .of_task(task.id)?
            .into_iter()
            .find(|conversation| conversation.kind == owner.kind);
        let launch = match &earlier {
            Some(conversation) => AgentLaunch {
                project,
                resume_session: Some(conversation.agent_conversation_id.clone()),
                owner: Some(owner),
                ..AgentLaunch::in_dir(&conversation.working_dir)
            },
            None => AgentLaunch {
                owner: Some(owner),
                ..AgentLaunch::in_dir(project)
            },
        };
        self.supervisor
            .start(
                session,
                &self.agent.command(&launch),
                self.agent.session_setup(&launch),
            )
            .await?;
        if earlier.is_none() {
            let text = first_prompt(owner.kind, &task);
            self.supervisor
                .order(session, SessionOrder::SendPrompt { text })?;
        }
        if task.stage != Stage::InProgress {
            self.tasks.send_to(task.id, Stage::InProgress)?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum StartTaskError {
    Task(TaskError),
    Archived(TaskId),
    Start(StartError),
    Prompt(UnknownSession),
}

impl fmt::Display for StartTaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Task(error) => error.fmt(formatter),
            Self::Archived(TaskId(task)) => {
                write!(
                    formatter,
                    "task {task} is archived, unarchive it to start it"
                )
            }
            Self::Start(error) => error.fmt(formatter),
            Self::Prompt(_) => write!(formatter, "the agent stopped before it received the task"),
        }
    }
}

impl std::error::Error for StartTaskError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Task(error) => Some(error),
            Self::Start(error) => Some(error),
            Self::Prompt(error) => Some(error),
            Self::Archived(_) => None,
        }
    }
}

impl From<TaskError> for StartTaskError {
    fn from(error: TaskError) -> Self {
        Self::Task(error)
    }
}

impl From<StartError> for StartTaskError {
    fn from(error: StartError) -> Self {
        Self::Start(error)
    }
}

impl From<UnknownSession> for StartTaskError {
    fn from(error: UnknownSession) -> Self {
        Self::Prompt(error)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::acp::fake::{FakeAgent, FakeLauncher, Seen};
    use crate::acp::{PlainDialect, SessionSetup};
    use crate::agent::ConversationLog;
    use crate::process::CommandSpec;
    use crate::projects::{ProjectRepository, SqliteProjects};
    use crate::storage::Database;
    use crate::tasks::{Conversation, SqliteConversations, SqliteTasks, Task};
    use crate::testing::wait_until;

    const SHOP: &str = "/code/shop";

    struct TestAgent;

    impl AgentProfile for TestAgent {
        fn command(&self, launch: &AgentLaunch) -> CommandSpec {
            CommandSpec {
                program: "agent".into(),
                args: vec![],
                env: vec![],
                cwd: launch.working_dir.clone(),
            }
        }

        fn session_setup(&self, launch: &AgentLaunch) -> SessionSetup {
            SessionSetup {
                project: launch.project.clone(),
                cwd: launch.working_dir.clone(),
                resume: launch.resume_session.clone(),
                mode: None,
                model: None,
                meta: None,
                dialect: Arc::new(PlainDialect),
                owner: launch.owner,
            }
        }
    }

    struct Bench {
        launcher: Arc<FakeLauncher>,
        tasks: SqliteTasks,
        conversations: Arc<SqliteConversations>,
        supervisor: Supervisor<Arc<FakeLauncher>>,
    }

    impl Bench {
        fn new() -> Self {
            let database = Database::in_memory().unwrap();
            SqliteProjects::new(database.clone()).add(SHOP).unwrap();
            let launcher = Arc::new(FakeLauncher::default());
            let conversations = Arc::new(SqliteConversations::new(database.clone()));
            let (supervisor, _updates) = Supervisor::new(launcher.clone(), conversations.clone());
            Self {
                launcher,
                tasks: SqliteTasks::new(database),
                conversations,
                supervisor,
            }
        }

        fn runner(&self) -> TaskRunner<'_, Arc<FakeLauncher>> {
            TaskRunner {
                tasks: &self.tasks,
                conversations: self.conversations.as_ref(),
                supervisor: &self.supervisor,
                agent: &TestAgent,
            }
        }

        fn task(&self, title: &str, objective: &str) -> Task {
            self.tasks.create(SHOP, title, objective).unwrap()
        }

        fn stage_of(&self, task: &Task) -> Stage {
            self.tasks.find(task.id).unwrap().task.stage
        }

        fn conversations_of(&self, task: &Task) -> Vec<Conversation> {
            self.conversations.of_task(task.id).unwrap()
        }
    }

    const SESSION: SessionId = SessionId(1);

    fn prompts(agent: &FakeAgent) -> Vec<String> {
        agent
            .seen()
            .into_iter()
            .filter_map(|seen| match seen {
                Seen::Prompt(text) => Some(text),
                _ => None,
            })
            .collect()
    }

    #[tokio::test]
    async fn a_started_task_runs_its_agent_in_the_project() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "Totals ignore discounts");
        let agent = FakeAgent::default();
        let log = bench.launcher.prepare(agent.clone());

        bench.runner().start(SESSION, task.id).await.unwrap();

        assert_eq!(
            log.lock()
                .unwrap()
                .launched
                .as_ref()
                .map(|command| &command.cwd),
            Some(&PathBuf::from(SHOP))
        );
        assert_eq!(agent.seen()[0], Seen::NewSession(SHOP.into()));
    }

    #[tokio::test]
    async fn a_started_task_gives_its_agent_the_title_and_the_objective() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "Totals ignore discounts");
        let agent = FakeAgent::default();
        bench.launcher.prepare(agent.clone());

        bench.runner().start(SESSION, task.id).await.unwrap();

        wait_until(|| !prompts(&agent).is_empty()).await;
        assert_eq!(
            prompts(&agent),
            [first_prompt(ConversationKind::Build, &task)]
        );
    }

    #[tokio::test]
    async fn a_started_task_keeps_its_build_conversation() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "");
        bench.launcher.prepare(FakeAgent::default());

        bench.runner().start(SESSION, task.id).await.unwrap();

        assert_eq!(
            bench.conversations_of(&task),
            [Conversation {
                task: task.id,
                kind: ConversationKind::Build,
                agent_conversation_id: "s1".into(),
                working_dir: SHOP.into(),
            }]
        );
    }

    #[tokio::test]
    async fn a_started_task_moves_to_in_progress() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "");
        bench.launcher.prepare(FakeAgent::default());

        bench.runner().start(SESSION, task.id).await.unwrap();

        assert_eq!(bench.stage_of(&task), Stage::InProgress);
    }

    #[tokio::test]
    async fn a_task_already_in_progress_keeps_its_place() {
        let bench = Bench::new();
        let first = bench.task("First", "");
        let second = bench.task("Second", "");
        bench.tasks.send_to(first.id, Stage::InProgress).unwrap();
        bench.tasks.send_to(second.id, Stage::InProgress).unwrap();
        bench.launcher.prepare(FakeAgent::default());

        bench.runner().start(SESSION, first.id).await.unwrap();

        let order: Vec<TaskId> = bench
            .tasks
            .list(SHOP)
            .unwrap()
            .into_iter()
            .map(|task| task.id)
            .collect();
        assert_eq!(order, [first.id, second.id]);
    }

    fn earlier_build(bench: &Bench, task: &Task, working_dir: &Path) {
        let owner = Owner {
            task: task.id,
            kind: ConversationKind::Build,
        };
        bench
            .conversations
            .record(owner, "s-old", working_dir)
            .unwrap();
    }

    fn said(line: &str) -> Vec<serde_json::Value> {
        vec![
            json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": line}}),
        ]
    }

    #[tokio::test]
    async fn a_task_with_a_build_conversation_resumes_it_where_it_ran() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "");
        earlier_build(&bench, &task, Path::new("/code/shop-cart"));
        let agent = FakeAgent::reading(said("fix the cart"));
        let log = bench.launcher.prepare(agent.clone());

        bench.runner().start(SESSION, task.id).await.unwrap();

        assert_eq!(
            log.lock()
                .unwrap()
                .launched
                .as_ref()
                .map(|command| &command.cwd),
            Some(&PathBuf::from("/code/shop-cart"))
        );
        assert!(agent.seen().contains(&Seen::Resume("s-old".into())));
        assert_eq!(bench.supervisor.running()[0].project, PathBuf::from(SHOP));
    }

    #[tokio::test]
    async fn a_resumed_task_is_not_given_its_task_again() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "");
        earlier_build(&bench, &task, Path::new(SHOP));
        let agent = FakeAgent::reading(said("fix the cart"));
        bench.launcher.prepare(agent.clone());
        bench.runner().start(SESSION, task.id).await.unwrap();

        bench
            .supervisor
            .order(
                SESSION,
                SessionOrder::SendPrompt {
                    text: "go on".into(),
                },
            )
            .unwrap();

        wait_until(|| !prompts(&agent).is_empty()).await;
        assert_eq!(prompts(&agent), ["go on"]);
    }

    #[tokio::test]
    async fn a_task_started_beyond_the_limit_changes_nothing() {
        let mut bench = Bench::new();
        bench.supervisor = bench.supervisor.with_limit(1);
        let busy = bench.task("Busy", "");
        let task = bench.task("Fix the cart", "");
        bench.launcher.prepare(FakeAgent::default());
        bench.runner().start(SessionId(1), busy.id).await.unwrap();
        let log = bench.launcher.prepare(FakeAgent::default());

        let refused = bench.runner().start(SessionId(2), task.id).await;

        assert!(matches!(
            refused,
            Err(StartTaskError::Start(StartError::LimitReached { limit: 1 }))
        ));
        assert_eq!(log.lock().unwrap().launched, None);
        assert_eq!(bench.stage_of(&task), Stage::Todo);
        assert_eq!(bench.conversations_of(&task), []);
    }

    #[tokio::test]
    async fn an_archived_task_cannot_start() {
        let bench = Bench::new();
        let task = bench.task("Fix the cart", "");
        bench.tasks.archive(task.id).unwrap();
        let log = bench.launcher.prepare(FakeAgent::default());

        let refused = bench.runner().start(SESSION, task.id).await;

        assert!(matches!(refused, Err(StartTaskError::Archived(id)) if id == task.id));
        assert_eq!(log.lock().unwrap().launched, None);
        assert_eq!(bench.stage_of(&task), Stage::Todo);
    }

    #[tokio::test]
    async fn an_unknown_task_cannot_start() {
        let bench = Bench::new();

        let refused = bench.runner().start(SESSION, TaskId(9)).await;

        assert!(matches!(
            refused,
            Err(StartTaskError::Task(TaskError::UnknownTask(TaskId(9))))
        ));
    }

    #[test]
    fn start_task_errors_explain_themselves() {
        let task = StartTaskError::from(TaskError::UnknownTask(TaskId(9)));
        let start = StartTaskError::from(StartError::LimitReached { limit: 3 });
        let prompt = StartTaskError::from(UnknownSession(SESSION));
        let archived = StartTaskError::Archived(TaskId(4));

        assert_eq!(task.to_string(), "task 9 no longer exists");
        assert_eq!(
            start.to_string(),
            "3 agents are already running, the most Julka runs at once"
        );
        assert_eq!(
            prompt.to_string(),
            "the agent stopped before it received the task"
        );
        assert_eq!(
            archived.to_string(),
            "task 4 is archived, unarchive it to start it"
        );
        assert!(std::error::Error::source(&archived).is_none());
        assert!(
            [task, start, prompt]
                .iter()
                .all(|error| std::error::Error::source(error).is_some())
        );
    }
}
