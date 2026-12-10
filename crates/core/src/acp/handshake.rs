use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
    InitializeRequest, LoadSessionRequest, Meta, NewSessionRequest, SessionConfigId,
    SessionConfigKind, SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelect,
    SessionConfigValueId, SessionId, SetSessionConfigOptionRequest, SetSessionModeRequest,
};
use agent_client_protocol::v1::{ActiveSession, ConnectionTo};
use agent_client_protocol::{Agent, Error};
use serde_json::Value;

use crate::acp::Dialect;
use crate::agent::ModelChoice;

#[derive(Debug, Clone)]
pub struct SessionSetup {
    pub project: PathBuf,
    pub cwd: PathBuf,
    pub resume: Option<String>,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub meta: Option<Meta>,
    pub dialect: Arc<dyn Dialect>,
}

#[derive(Debug)]
pub struct OpenedSession {
    pub session: ActiveSession<'static, Agent>,
    pub model: Option<String>,
    pub models: Vec<ModelChoice>,
    pub model_option: Option<SessionConfigId>,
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

pub async fn open(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
) -> Result<OpenedSession, OpenError> {
    let initialized = agent
        .send_request(InitializeRequest::new(ProtocolVersion::V1))
        .block_task()
        .await?;
    let can_resume = initialized.agent_capabilities.load_session;
    let (session, config) = start_session(agent, setup, can_resume).await?;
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

async fn start_session(
    agent: &ConnectionTo<Agent>,
    setup: &SessionSetup,
    can_resume: bool,
) -> Result<(ActiveSession<'static, Agent>, SessionConfig), OpenError> {
    match &setup.resume {
        Some(earlier) if can_resume => {
            let request =
                LoadSessionRequest::new(earlier.clone(), &setup.cwd).meta(setup.meta.clone());
            let loaded = agent
                .load_session_from(request)
                .block_task()
                .start_session()
                .await?;
            Ok((loaded.session, loaded.response.config_options))
        }
        Some(_) => Err(OpenError::CannotResume),
        None => {
            let request = NewSessionRequest::new(&setup.cwd).meta(setup.meta.clone());
            let created = agent
                .build_session_from(request)
                .block_task()
                .start_session()
                .await?;
            Ok((created.session, created.response.config_options))
        }
    }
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
                Ok(open(&agent, &setup).await.map(|opened| Opened {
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
