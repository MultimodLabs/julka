use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    InitializeRequest, InitializeResponse, LoadSessionRequest, Meta, NewSessionRequest,
    ResumeSessionRequest, SessionConfigId, SessionConfigKind, SessionConfigOption,
    SessionConfigOptionCategory, SessionConfigSelect, SessionConfigValueId, SessionId,
    SessionNotification, SetSessionConfigOptionRequest, SetSessionModeRequest,
};
use agent_client_protocol::v1::{ActiveSession, ConnectionTo};
use agent_client_protocol::{Agent, Error, UntypedMessage};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::acp::Dialect;
use crate::agent::{ModelChoice, Owner};

#[derive(Debug, Clone)]
pub struct SessionSetup {
    pub project: PathBuf,
    pub cwd: PathBuf,
    pub resume: Option<String>,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub meta: Option<Meta>,
    pub dialect: Arc<dyn Dialect>,
    pub owner: Option<Owner>,
}

#[derive(Debug)]
pub struct OpenedSession {
    pub session: ActiveSession<'static, Agent>,
    pub model: Option<String>,
    pub models: Vec<ModelChoice>,
    pub model_option: Option<SessionConfigId>,
    pub replays_shown_history: bool,
}

#[derive(Debug)]
pub enum OpenError {
    CannotResume,
    NoModelChoice,
    Agent(Error),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::CannotResume => write!(f, "this agent cannot resume an earlier session"),
            OpenError::NoModelChoice => write!(f, "this agent does not let Julka choose a model"),
            OpenError::Agent(error) => write!(f, "the agent could not open the session: {error}"),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<Error> for OpenError {
    fn from(error: Error) -> Self {
        OpenError::Agent(error)
    }
}

type SessionConfig = Option<Vec<SessionConfigOption>>;

const READ_HISTORY: &str = "_session/read";
const SESSION_UPDATE: &str = "session/update";

type Listener = (SessionId, UnboundedSender<SessionNotification>);

#[derive(Debug, Clone, Default)]
pub struct HistoryTap {
    listener: Arc<Mutex<Option<Listener>>>,
}

impl HistoryTap {
    pub fn catch(&self, message: UntypedMessage) -> Option<UntypedMessage> {
        let listener = self.listener.lock().unwrap();
        let heard = listener
            .as_ref()
            .filter(|_| message.method == SESSION_UPDATE)
            .and_then(|(session, listener)| {
                let notification: SessionNotification =
                    serde_json::from_value(message.params.clone()).ok()?;
                (notification.session_id == *session).then_some((listener, notification))
            });
        match heard {
            Some((listener, notification)) => {
                let _ = listener.send(notification);
                None
            }
            None => Some(message),
        }
    }

    fn listen(&self, session: SessionId) -> Listening<'_> {
        let (listener, heard) = unbounded_channel();
        *self.listener.lock().unwrap() = Some((session, listener));
        Listening { tap: self, heard }
    }
}

struct Listening<'a> {
    tap: &'a HistoryTap,
    heard: UnboundedReceiver<SessionNotification>,
}

impl Listening<'_> {
    fn heard(mut self) -> Vec<SessionNotification> {
        std::iter::from_fn(|| self.heard.try_recv().ok()).collect()
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        *self.tap.listener.lock().unwrap() = None;
    }
}

struct Capabilities {
    loads: bool,
    resumes: bool,
    reads_history: bool,
}

impl From<InitializeResponse> for Capabilities {
    fn from(initialized: InitializeResponse) -> Self {
        let reads_history = initialized
            .meta
            .as_ref()
            .and_then(|meta| meta.get("sessionRead"))
            .and_then(|read| read.get("supported"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let capabilities = initialized.agent_capabilities;
        Self {
            loads: capabilities.load_session,
            resumes: capabilities.session_capabilities.resume.is_some(),
            reads_history,
        }
    }
}

pub async fn open(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    tap: &HistoryTap,
    shown: &mut (dyn FnMut(SessionNotification) + Send),
) -> Result<OpenedSession, OpenError> {
    let capabilities: Capabilities = agent
        .send_request(InitializeRequest::new(ProtocolVersion::V1))
        .block_task()
        .await?
        .into();
    let history = match &setup.resume {
        Some(earlier) if capabilities.resumes && capabilities.reads_history => {
            read_history(agent, setup, earlier, tap).await
        }
        _ => None,
    };
    let read = history.is_some();
    history.into_iter().flatten().for_each(shown);
    let (session, config, replays_shown_history) =
        start_session(agent, setup, &capabilities, read).await?;
    let id = session.session_id().clone();
    if let Some(mode) = &setup.mode {
        agent
            .send_request(SetSessionModeRequest::new(id.clone(), mode.clone()))
            .block_task()
            .await?;
    }
    let config = match &setup.model {
        Some(model) => choose_model(agent, &id, model, config).await?,
        None => config,
    };
    let offered = config.as_deref().and_then(model_choice);
    Ok(OpenedSession {
        session,
        model: offered.map(|(_, select)| select.current_value.to_string()),
        models: offered
            .map(|(_, select)| listed(&serde_json::to_value(&select.options).unwrap_or_default()))
            .unwrap_or_default(),
        model_option: offered.map(|(option, _)| option.id.clone()),
        replays_shown_history,
    })
}

fn listed(options: &Value) -> Vec<ModelChoice> {
    options
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|option| match option.get("options") {
            Some(group) => listed(group),
            None => model_of(option).into_iter().collect(),
        })
        .collect()
}

fn model_of(option: &Value) -> Option<ModelChoice> {
    Some(ModelChoice {
        id: option["value"].as_str()?.to_owned(),
        name: option["name"].as_str()?.to_owned(),
    })
}

async fn read_history(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    earlier: &str,
    tap: &HistoryTap,
) -> Option<Vec<SessionNotification>> {
    let request = UntypedMessage::new(
        READ_HISTORY,
        json!({"sessionId": earlier, "cwd": setup.cwd}),
    )
    .ok()?;
    let listening = tap.listen(SessionId::new(earlier));
    agent.send_request(request).block_task().await.ok()?;
    Some(listening.heard())
}

type Started = (ActiveSession<'static, Agent>, SessionConfig);

async fn start_session(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    capabilities: &Capabilities,
    history_read: bool,
) -> Result<(ActiveSession<'static, Agent>, SessionConfig, bool), OpenError> {
    match &setup.resume {
        Some(earlier) if history_read => match resume(agent, setup, earlier).await {
            Ok((session, config)) => Ok((session, config, false)),
            Err(error) if !capabilities.loads => Err(error),
            Err(_) => load(agent, setup, earlier)
                .await
                .map(|(session, config)| (session, config, true)),
        },
        Some(earlier) if capabilities.loads => load(agent, setup, earlier)
            .await
            .map(|(session, config)| (session, config, false)),
        Some(_) => Err(OpenError::CannotResume),
        None => {
            let request = NewSessionRequest::new(&setup.cwd).meta(setup.meta.clone());
            let created = agent
                .build_session_from(request)
                .block_task()
                .start_session()
                .await?;
            Ok((created.session, created.response.config_options, false))
        }
    }
}

async fn resume(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    earlier: &str,
) -> Result<Started, OpenError> {
    let request =
        ResumeSessionRequest::new(earlier.to_owned(), &setup.cwd).meta(setup.meta.clone());
    let resumed = agent
        .resume_session_from(request)
        .block_task()
        .start_session()
        .await?;
    Ok((resumed.session, resumed.response.config_options))
}

async fn load(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    earlier: &str,
) -> Result<Started, OpenError> {
    let request = LoadSessionRequest::new(earlier.to_owned(), &setup.cwd).meta(setup.meta.clone());
    let loaded = agent
        .load_session_from(request)
        .block_task()
        .start_session()
        .await?;
    Ok((loaded.session, loaded.response.config_options))
}

async fn choose_model(
    agent: &ConnectionTo<Agent>,
    id: &SessionId,
    model: &str,
    config: SessionConfig,
) -> Result<SessionConfig, OpenError> {
    let (model_option, _) = config
        .as_deref()
        .and_then(model_choice)
        .ok_or(OpenError::NoModelChoice)?;
    let chosen = agent
        .send_request(SetSessionConfigOptionRequest::new(
            id.clone(),
            model_option.id.clone(),
            SessionConfigValueId::new(model.to_owned()),
        ))
        .block_task()
        .await?;
    Ok(Some(chosen.config_options))
}

pub(crate) fn chosen_model(config: &[SessionConfigOption]) -> Option<(SessionConfigId, String)> {
    model_choice(config)
        .map(|(option, select)| (option.id.clone(), select.current_value.to_string()))
}

fn model_choice(
    config: &[SessionConfigOption],
) -> Option<(&SessionConfigOption, &SessionConfigSelect)> {
    config.iter().find_map(|option| match &option.kind {
        SessionConfigKind::Select(select)
            if option.category == Some(SessionConfigOptionCategory::Model) =>
        {
            Some((option, select))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use agent_client_protocol::v1::schema::{
        AgentCapabilities, InitializeRequest, InitializeResponse, LoadSessionRequest,
        LoadSessionResponse, NewSessionRequest, NewSessionResponse, SessionConfigOption,
        SessionConfigOptionCategory, SessionConfigSelectGroup, SessionConfigSelectOption,
        SessionConfigSelectOptions, SetSessionConfigOptionRequest, SetSessionConfigOptionResponse,
        SetSessionModeRequest, SetSessionModeResponse,
    };
    use agent_client_protocol::{Channel, Client, on_receive_request};

    use serde_json::json;

    use super::*;
    use crate::acp::PlainDialect;

    #[test]
    fn claude_reads_history_and_resumes_sessions() {
        let initialized: InitializeResponse = serde_json::from_str(include_str!(
            "../../tests/fixtures/acp_claude_initialize.json"
        ))
        .unwrap();

        let capabilities = Capabilities::from(initialized);

        assert!(capabilities.loads && capabilities.resumes && capabilities.reads_history);
    }

    #[derive(Clone, Copy)]
    struct FakeAgent {
        can_load: bool,
        has_model_choice: bool,
        groups_models: bool,
        refuses_modes: bool,
    }

    const CLAUDE_LIKE: FakeAgent = FakeAgent {
        can_load: true,
        has_model_choice: true,
        groups_models: false,
        refuses_modes: false,
    };

    fn models() -> Vec<SessionConfigSelectOption> {
        [("default", "Default"), ("haiku", "Haiku")]
            .map(|(id, name)| SessionConfigSelectOption::new(id, name))
            .into()
    }

    fn offered_models() -> Vec<ModelChoice> {
        [("default", "Default"), ("haiku", "Haiku")]
            .map(|(id, name)| ModelChoice {
                id: id.into(),
                name: name.into(),
            })
            .into()
    }

    fn model_options(current: &str, grouped: bool) -> Vec<SessionConfigOption> {
        let models: SessionConfigSelectOptions = if grouped {
            vec![SessionConfigSelectGroup::new("claude", "Claude", models())].into()
        } else {
            models().into()
        };
        vec![
            SessionConfigOption::select(
                "effort",
                "Effort",
                "high",
                vec![SessionConfigSelectOption::new("high", "High")],
            ),
            SessionConfigOption::select("model", "Model", current.to_owned(), models)
                .category(SessionConfigOptionCategory::Model),
        ]
    }

    impl FakeAgent {
        fn config(self, current_model: &str) -> Option<Vec<SessionConfigOption>> {
            self.has_model_choice
                .then(|| model_options(current_model, self.groups_models))
        }

        fn serve(
            self,
            channel: Channel,
            requests: Arc<Mutex<Vec<String>>>,
        ) -> impl Future<Output = Result<(), Error>> + Send {
            let log = move |request: String| requests.lock().unwrap().push(request);
            let (on_init, on_new, on_load, on_mode, on_model) =
                (log.clone(), log.clone(), log.clone(), log.clone(), log);
            Agent
                .v1()
                .on_receive_request(
                    async move |request: InitializeRequest, responder, _client| {
                        on_init("initialize".into());
                        responder.respond(
                            InitializeResponse::new(request.protocol_version).agent_capabilities(
                                AgentCapabilities::new().load_session(self.can_load),
                            ),
                        )
                    },
                    on_receive_request!(),
                )
                .on_receive_request(
                    async move |request: NewSessionRequest, responder, _client| {
                        on_new(format!(
                            "new in {}{}",
                            request.cwd.display(),
                            with_meta(request.meta)
                        ));
                        responder.respond(
                            NewSessionResponse::new("fresh").config_options(self.config("default")),
                        )
                    },
                    on_receive_request!(),
                )
                .on_receive_request(
                    async move |request: LoadSessionRequest, responder, _client| {
                        on_load(format!(
                            "load {} in {}{}",
                            request.session_id,
                            request.cwd.display(),
                            with_meta(request.meta)
                        ));
                        responder.respond(
                            LoadSessionResponse::new().config_options(self.config("haiku")),
                        )
                    },
                    on_receive_request!(),
                )
                .on_receive_request(
                    async move |request: SetSessionModeRequest, responder, _client| {
                        on_mode(format!(
                            "mode {} for {}",
                            request.mode_id, request.session_id
                        ));
                        if self.refuses_modes {
                            return responder.respond_with_error(Error::invalid_params());
                        }
                        responder.respond(SetSessionModeResponse::new())
                    },
                    on_receive_request!(),
                )
                .on_receive_request(
                    async move |request: SetSessionConfigOptionRequest, responder, _client| {
                        let chosen = request.value.as_value_id().unwrap().to_string();
                        on_model(format!(
                            "{} {} for {}",
                            request.config_id, chosen, request.session_id
                        ));
                        responder.respond(SetSessionConfigOptionResponse::new(model_options(
                            &chosen, false,
                        )))
                    },
                    on_receive_request!(),
                )
                .connect_to(channel)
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

    fn with_meta(meta: Option<Meta>) -> String {
        meta.map(|meta| format!(" with {}", Value::Object(meta)))
            .unwrap_or_default()
    }

    fn agent_options() -> Option<Meta> {
        json!({"claudeCode": {"options": {"settings": {"remoteControlAtStartup": false}}}})
            .as_object()
            .cloned()
    }

    #[tokio::test]
    async fn a_new_session_carries_the_agent_options() {
        let with_options = SessionSetup {
            meta: agent_options(),
            ..setup()
        };

        let (_, requests) = open_with(CLAUDE_LIKE, with_options).await;

        assert_eq!(
            requests[1],
            r#"new in /repo with {"claudeCode":{"options":{"settings":{"remoteControlAtStartup":false}}}}"#
        );
    }

    #[tokio::test]
    async fn a_loaded_session_carries_the_agent_options() {
        let with_options = SessionSetup {
            resume: Some("earlier".into()),
            meta: agent_options(),
            ..setup()
        };

        let (_, requests) = open_with(CLAUDE_LIKE, with_options).await;

        assert!(requests[1].starts_with("load earlier in /repo with {"));
    }

    #[derive(Debug, PartialEq)]
    struct Opened {
        id: String,
        model: Option<String>,
        models: Vec<ModelChoice>,
    }

    async fn open_with(
        agent: FakeAgent,
        setup: SessionSetup,
    ) -> (Result<Opened, OpenError>, Vec<String>) {
        let (client_side, agent_side) = Channel::duplex();
        let requests = Arc::new(Mutex::new(Vec::new()));
        tokio::spawn(agent.serve(agent_side, requests.clone()));

        let opened = Client
            .v1()
            .connect_with(client_side, async |agent: ConnectionTo<Agent>| {
                Ok(open(&agent, &setup, &HistoryTap::default(), &mut drop)
                    .await
                    .map(|opened| Opened {
                        id: opened.session.session_id().to_string(),
                        model: opened.model,
                        models: opened.models,
                    }))
            })
            .await
            .unwrap();

        let requests = requests.lock().unwrap().clone();
        (opened, requests)
    }

    #[tokio::test]
    async fn a_new_session_is_created_in_the_project() {
        let (opened, requests) = open_with(CLAUDE_LIKE, setup()).await;

        assert_eq!(
            opened.unwrap(),
            Opened {
                id: "fresh".into(),
                model: Some("default".into()),
                models: offered_models(),
            }
        );
        assert_eq!(requests, ["initialize", "new in /repo"]);
    }

    #[tokio::test]
    async fn an_earlier_session_is_loaded_back() {
        let resume = SessionSetup {
            resume: Some("earlier".into()),
            ..setup()
        };

        let (opened, requests) = open_with(CLAUDE_LIKE, resume).await;

        assert_eq!(
            opened.unwrap(),
            Opened {
                id: "earlier".into(),
                model: Some("haiku".into()),
                models: offered_models(),
            }
        );
        assert_eq!(requests, ["initialize", "load earlier in /repo"]);
    }

    #[tokio::test]
    async fn an_agent_that_cannot_load_sessions_cannot_resume_one() {
        let agent = FakeAgent {
            can_load: false,
            ..CLAUDE_LIKE
        };
        let resume = SessionSetup {
            resume: Some("earlier".into()),
            ..setup()
        };

        let (opened, requests) = open_with(agent, resume).await;

        assert!(matches!(opened, Err(OpenError::CannotResume)));
        assert_eq!(requests, ["initialize"]);
    }

    #[tokio::test]
    async fn the_asked_mode_and_model_are_chosen_once_the_session_is_open() {
        let chosen = SessionSetup {
            mode: Some("default".into()),
            model: Some("haiku".into()),
            ..setup()
        };

        let (opened, requests) = open_with(CLAUDE_LIKE, chosen).await;

        assert_eq!(opened.unwrap().model, Some("haiku".into()));
        assert_eq!(
            requests,
            [
                "initialize",
                "new in /repo",
                "mode default for fresh",
                "model haiku for fresh",
            ]
        );
    }

    #[tokio::test]
    async fn an_agent_without_a_model_choice_reports_no_model() {
        let agent = FakeAgent {
            has_model_choice: false,
            ..CLAUDE_LIKE
        };

        let (opened, _) = open_with(agent, setup()).await;

        let opened = opened.unwrap();
        assert_eq!(opened.model, None);
        assert_eq!(opened.models, []);
    }

    #[tokio::test]
    async fn models_offered_in_groups_are_listed_together() {
        let agent = FakeAgent {
            groups_models: true,
            ..CLAUDE_LIKE
        };

        let (opened, _) = open_with(agent, setup()).await;

        assert_eq!(opened.unwrap().models, offered_models());
    }

    #[tokio::test]
    async fn a_model_cannot_be_chosen_on_an_agent_without_a_model_choice() {
        let agent = FakeAgent {
            has_model_choice: false,
            ..CLAUDE_LIKE
        };
        let chosen = SessionSetup {
            model: Some("haiku".into()),
            ..setup()
        };

        let (opened, requests) = open_with(agent, chosen).await;

        assert!(matches!(opened, Err(OpenError::NoModelChoice)));
        assert_eq!(requests, ["initialize", "new in /repo"]);
    }

    #[tokio::test]
    async fn a_request_the_agent_refuses_is_an_error() {
        let agent = FakeAgent {
            refuses_modes: true,
            ..CLAUDE_LIKE
        };
        let chosen = SessionSetup {
            mode: Some("plan".into()),
            ..setup()
        };

        let (opened, _) = open_with(agent, chosen).await;

        assert!(matches!(opened, Err(OpenError::Agent(_))));
    }

    #[test]
    fn open_errors_explain_themselves() {
        assert_eq!(
            OpenError::CannotResume.to_string(),
            "this agent cannot resume an earlier session"
        );
        assert_eq!(
            OpenError::NoModelChoice.to_string(),
            "this agent does not let Julka choose a model"
        );
        assert!(
            OpenError::Agent(Error::invalid_params())
                .to_string()
                .starts_with("the agent could not open the session: ")
        );
    }
}
