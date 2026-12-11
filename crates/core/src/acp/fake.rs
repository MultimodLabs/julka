use std::collections::VecDeque;
use std::future::pending;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, InitializeRequest, InitializeResponse,
    ListSessionsRequest, ListSessionsResponse, LoadSessionRequest, LoadSessionResponse,
    NewSessionRequest, NewSessionResponse, PermissionOption, PermissionOptionKind, PromptRequest,
    PromptResponse, RequestPermissionOutcome, RequestPermissionRequest, ResumeSessionRequest,
    ResumeSessionResponse, SessionCapabilities, SessionConfigOption, SessionConfigOptionCategory,
    SessionConfigSelectOption, SessionId, SessionInfo, SessionListCapabilities,
    SessionNotification, SessionResumeCapabilities, SetSessionConfigOptionRequest,
    SetSessionConfigOptionResponse, StopReason, ToolCallUpdate,
};
use agent_client_protocol::{
    Agent, Channel, Client, ConnectTo, DynConnectTo, Error, UntypedMessage,
    on_receive_notification, on_receive_request,
};
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::acp::AgentLauncher;
use crate::agent::{AgentEvent, ModelChoice};
use crate::process::{AgentHandle, CommandSpec};

pub(crate) enum Step {
    Say(Value),
    Ask(Vec<PermissionOption>),
    AskTwice,
    AskSomethingElse,
    SayGarbage,
    Note,
    End(StopReason),
    Fail(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Seen {
    NewSession(PathBuf),
    Prompt(String),
    Model(String),
    List(PathBuf, Option<String>),
    Answer(RequestPermissionOutcome),
    Refusal(String),
    Cancel,
    Read(String),
    Resume(String),
    Load(String),
}

#[derive(Clone, Default)]
pub(crate) struct FakeAgent {
    turns: Arc<Mutex<VecDeque<Vec<Step>>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    quit: Arc<Notify>,
    broken: Option<Arc<Notify>>,
    refuses_sessions: bool,
    silent: bool,
    offers_models: bool,
    lists_sessions: bool,
    refuses_listing: bool,
    history: Option<Vec<Value>>,
    reads_history: bool,
    fails_reading: bool,
    refuses_resume: bool,
    cannot_load: bool,
    resume_gate: Option<Arc<Notify>>,
}

pub(crate) fn tool_call(id: &str) -> Value {
    json!({"toolCallId": id, "name": "Bash", "title": "Run tests", "rawInput": {"command": "cargo test"}})
}

fn past_session(id: &str, cwd: &std::path::Path, title: Option<&str>) -> SessionInfo {
    SessionInfo::new(id.to_owned(), cwd.to_path_buf())
        .title(title.map(str::to_owned))
        .updated_at("2026-12-01T10:00:00Z".to_owned())
}

const OFFERED_MODELS: [&str; 2] = ["opus", "haiku"];

fn model_options(current: &str) -> Vec<SessionConfigOption> {
    let models: Vec<SessionConfigSelectOption> = OFFERED_MODELS
        .map(|model| SessionConfigSelectOption::new(model, model))
        .into();
    vec![
        SessionConfigOption::select("model", "Model", current.to_owned(), models)
            .category(SessionConfigOptionCategory::Model),
    ]
}

pub(crate) fn options() -> Vec<PermissionOption> {
    [
        ("yes", PermissionOptionKind::AllowOnce),
        ("always", PermissionOptionKind::AllowAlways),
        ("no", PermissionOptionKind::RejectOnce),
    ]
    .map(|(id, kind)| PermissionOption::new(id, id, kind))
    .into()
}

impl FakeAgent {
    pub(crate) fn refusing_sessions() -> Self {
        Self {
            refuses_sessions: true,
            ..Self::default()
        }
    }

    pub(crate) fn offering_models() -> Self {
        Self {
            offers_models: true,
            ..Self::default()
        }
    }

    pub(crate) fn listing_sessions() -> Self {
        Self {
            lists_sessions: true,
            ..Self::default()
        }
    }

    pub(crate) fn refusing_to_list() -> Self {
        Self {
            refuses_listing: true,
            ..Self::listing_sessions()
        }
    }

    pub(crate) fn remembering(history: Vec<Value>) -> Self {
        Self {
            history: Some(history),
            ..Self::default()
        }
    }

    pub(crate) fn reading(history: Vec<Value>) -> Self {
        Self {
            reads_history: true,
            ..Self::remembering(history)
        }
    }

    pub(crate) fn failing_to_read(history: Vec<Value>) -> Self {
        Self {
            fails_reading: true,
            ..Self::reading(history)
        }
    }

    pub(crate) fn refusing_resume(history: Vec<Value>) -> Self {
        Self {
            refuses_resume: true,
            ..Self::reading(history)
        }
    }

    pub(crate) fn stuck_with(history: Vec<Value>) -> Self {
        Self {
            cannot_load: true,
            ..Self::refusing_resume(history)
        }
    }

    pub(crate) fn holding_resume(self) -> Self {
        Self {
            resume_gate: Some(Arc::default()),
            ..self
        }
    }

    pub(crate) fn finishes_resuming(&self) {
        self.resume_gate
            .as_ref()
            .expect("the fake agent was not built to hold its resume")
            .notify_one();
    }

    pub(crate) fn started_event(&self) -> AgentEvent {
        let (model, models) = if self.offers_models {
            let models = OFFERED_MODELS.map(|model| ModelChoice {
                id: model.into(),
                name: model.into(),
            });
            ("opus", models.into())
        } else {
            ("", vec![])
        };
        AgentEvent::SessionStarted {
            session_id: "s1".into(),
            model: model.into(),
            models,
        }
    }

    pub(crate) fn silent() -> Self {
        Self {
            silent: true,
            ..Self::default()
        }
    }

    pub(crate) fn plays(&self, steps: Vec<Step>) {
        self.turns.lock().unwrap().push_back(steps);
    }

    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub(crate) fn quits(&self) {
        self.quit.notify_one();
    }

    pub(crate) fn breakable(self) -> Self {
        Self {
            broken: Some(Arc::default()),
            ..self
        }
    }

    pub(crate) fn breaks_the_connection(&self) {
        self.broken.as_ref().unwrap().notify_one();
    }

    pub(crate) fn connect(&self) -> DynConnectTo<Client> {
        let (client_side, agent_side) = Channel::duplex();
        tokio::spawn(self.clone().serve(agent_side));
        match &self.broken {
            Some(broken) => DynConnectTo::new(BreakableTransport {
                channel: client_side,
                broken: broken.clone(),
            }),
            None => DynConnectTo::new(client_side),
        }
    }

    async fn serve(self, channel: Channel) -> Result<(), Error> {
        let (on_new, on_load, on_prompt, on_cancel, on_model, on_list) = (
            self.clone(),
            self.clone(),
            self.clone(),
            self.clone(),
            self.clone(),
            self.clone(),
        );
        let (on_read, on_resume) = (self.clone(), self.clone());
        let quit = self.quit.clone();
        Agent
            .v1()
            .on_receive_request(
                async move |request: InitializeRequest, responder, _client| {
                    if self.silent {
                        pending::<()>().await;
                    }
                    let listing = self
                        .lists_sessions
                        .then(SessionListCapabilities::new);
                    let resume = self.reads_history.then(SessionResumeCapabilities::new);
                    let reading = self
                        .reads_history
                        .then(|| json!({"sessionRead": {"supported": true}}))
                        .and_then(|meta| meta.as_object().cloned());
                    responder.respond(
                        InitializeResponse::new(request.protocol_version)
                            .agent_capabilities(
                                AgentCapabilities::new()
                                    .load_session(self.history.is_some() && !self.cannot_load)
                                    .session_capabilities(
                                        SessionCapabilities::new().list(listing).resume(resume),
                                    ),
                            )
                            .meta(reading),
                    )
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: NewSessionRequest, responder, _client| {
                    on_new.saw(Seen::NewSession(request.cwd));
                    if on_new.refuses_sessions {
                        return responder.respond_with_error(Error::auth_required());
                    }
                    let models = on_new.offers_models.then(|| model_options("opus"));
                    responder.respond(NewSessionResponse::new("s1").config_options(models))
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: LoadSessionRequest, responder, client| {
                    on_load.saw(Seen::Load(request.session_id.to_string()));
                    on_load.tell_history(&client, &request.session_id)?;
                    responder.respond(LoadSessionResponse::new())
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: ResumeSessionRequest, responder, _client| {
                    on_resume.saw(Seen::Resume(request.session_id.to_string()));
                    if on_resume.refuses_resume {
                        return responder.respond_with_error(Error::internal_error());
                    }
                    if let Some(gate) = &on_resume.resume_gate {
                        gate.notified().await;
                    }
                    responder.respond(ResumeSessionResponse::new())
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: PromptRequest, responder, client| {
                    let text = json!(request.prompt)[0]["text"].as_str().unwrap().to_owned();
                    on_prompt.saw(Seen::Prompt(text));
                    let steps = on_prompt
                        .turns
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or_default();
                    let agent = on_prompt.clone();
                    let session = request.session_id;
                    let connection = client.clone();
                    client.spawn(async move {
                        for step in steps {
                            match step {
                                Step::Say(update) => connection.send_notification(
                                    serde_json::from_value::<SessionNotification>(
                                        json!({"sessionId": session, "update": update}),
                                    )
                                    .unwrap(),
                                )?,
                                Step::Ask(options) => {
                                    agent.ask(&connection, &session, options).await
                                }
                                Step::AskTwice => {
                                    tokio::join!(
                                        agent.ask(&connection, &session, options()),
                                        agent.ask(&connection, &session, options()),
                                    );
                                }
                                Step::AskSomethingElse => {
                                    agent.ask_something_else(&connection, &session).await
                                }
                                Step::SayGarbage => connection.send_notification(untyped(
                                    "session/update",
                                    json!({"sessionId": session, "update": {"sessionUpdate": "agent_message_chunk"}}),
                                ))?,
                                Step::Note => connection.send_notification(untyped(
                                    "_fake/note",
                                    json!({"sessionId": session}),
                                ))?,
                                Step::End(reason) => {
                                    return responder.respond(PromptResponse::new(reason));
                                }
                                Step::Fail(message) => {
                                    return responder
                                        .respond_with_error(Error::new(-32000, message));
                                }
                            }
                        }
                        pending().await
                    })
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: SetSessionConfigOptionRequest, responder, _client| {
                    let chosen = request.value.as_value_id().unwrap().to_string();
                    on_model.saw(Seen::Model(chosen.clone()));
                    match chosen.as_str() {
                        "unconfirmed" => {
                            return responder.respond(SetSessionConfigOptionResponse::new(vec![]));
                        }
                        "stubborn" => {
                            return responder
                                .respond(SetSessionConfigOptionResponse::new(model_options("opus")));
                        }
                        "slow" => {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            return responder
                                .respond(SetSessionConfigOptionResponse::new(model_options("slow")));
                        }
                        _ => {}
                    }
                    if !OFFERED_MODELS.contains(&chosen.as_str()) {
                        return responder.respond_with_error(Error::invalid_params());
                    }
                    responder.respond(SetSessionConfigOptionResponse::new(model_options(&chosen)))
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: ListSessionsRequest, responder, _client| {
                    let cwd = request.cwd.unwrap_or_default();
                    on_list.saw(Seen::List(cwd.clone(), request.cursor.clone()));
                    if on_list.refuses_listing || cwd == Path::new("/broken") {
                        return responder.respond_with_error(Error::internal_error());
                    }
                    if cwd == Path::new("/slow") {
                        pending::<()>().await;
                    }
                    if cwd.starts_with("/lagging") {
                        tokio::time::sleep(Duration::from_millis(80)).await;
                    }
                    let folder = cwd.file_name().unwrap_or_default().to_string_lossy();
                    let page = match request.cursor.as_deref() {
                        None if cwd != Path::new("/repo") => ListSessionsResponse::new(vec![
                            past_session(&format!("s-{folder}"), &cwd, None)
                                .updated_at("2026-12-05T10:00:00Z".to_owned()),
                        ]),
                        None => ListSessionsResponse::new(vec![
                            past_session("s-new", &cwd, Some("Fix the build")),
                            past_session("s-old", &cwd, None),
                        ])
                        .next_cursor("2".to_owned()),
                        Some(_) => ListSessionsResponse::new(vec![past_session(
                            "s-oldest",
                            &cwd,
                            Some("First steps"),
                        )]),
                    };
                    responder.respond(page)
                },
                on_receive_request!(),
            )
            .on_receive_request(
                async move |request: UntypedMessage, responder, client| {
                    let session =
                        SessionId::new(request.params["sessionId"].as_str().unwrap_or_default());
                    on_read.saw(Seen::Read(session.to_string()));
                    if request.method != "_session/read" || on_read.fails_reading {
                        return responder.respond_with_error(Error::method_not_found());
                    }
                    on_read.tell_history(&client, &session)?;
                    responder.respond(json!({}))
                },
                on_receive_request!(),
            )
            .on_receive_notification(
                async move |_: CancelNotification, _client| {
                    on_cancel.saw(Seen::Cancel);
                    Ok(())
                },
                on_receive_notification!(),
            )
            .connect_with(channel, async |_client: ConnectionTo<Client>| {
                quit.notified().await;
                Ok(())
            })
            .await
    }

    async fn ask(
        &self,
        client: &ConnectionTo<Client>,
        session: &SessionId,
        options: Vec<PermissionOption>,
    ) {
        let call: ToolCallUpdate = serde_json::from_value(tool_call("t1")).unwrap();
        let asked = client
            .send_request(RequestPermissionRequest::new(
                session.clone(),
                call,
                options,
            ))
            .block_task()
            .await;
        self.saw(Seen::Answer(asked.unwrap().outcome));
    }

    async fn ask_something_else(&self, client: &ConnectionTo<Client>, session: &SessionId) {
        let question = untyped("_fake/question", json!({"sessionId": session}));
        let refused = client
            .send_request(question)
            .block_task()
            .await
            .unwrap_err();
        self.saw(Seen::Refusal(refused.message));
    }

    fn tell_history(
        &self,
        client: &ConnectionTo<Client>,
        session: &SessionId,
    ) -> Result<(), Error> {
        for update in self.history.clone().unwrap_or_default() {
            client.send_notification(
                serde_json::from_value::<SessionNotification>(
                    json!({"sessionId": session, "update": update}),
                )
                .unwrap(),
            )?;
        }
        Ok(())
    }

    fn saw(&self, seen: Seen) {
        self.seen.lock().unwrap().push(seen);
    }
}

fn untyped(method: &str, params: Value) -> UntypedMessage {
    UntypedMessage::new(method, params).unwrap()
}

pub(crate) struct BreakableTransport {
    channel: Channel,
    broken: Arc<Notify>,
}

impl ConnectTo<Client> for BreakableTransport {
    async fn connect_to(self, agent: impl ConnectTo<Agent>) -> Result<(), Error> {
        tokio::select! {
            connected = ConnectTo::<Client>::connect_to(self.channel, agent) => connected,
            () = self.broken.notified() => Err(Error::internal_error()),
        }
    }
}

#[derive(Default)]
pub(crate) struct HandleLog {
    pub(crate) launched: Option<CommandSpec>,
    pub(crate) stopped: bool,
    pub(crate) stop_fails: bool,
    pub(crate) stop_panics: bool,
    pub(crate) stop_delay: Duration,
}

pub(crate) struct FakeHandle {
    log: Arc<Mutex<HandleLog>>,
}

impl AgentHandle for FakeHandle {
    fn error_output(&self) -> Vec<String> {
        vec!["Not logged in".into()]
    }

    fn has_exited(&mut self) -> bool {
        self.log.lock().unwrap().stopped
    }

    async fn stop(&mut self) -> io::Result<()> {
        let (delay, fails) = {
            let mut log = self.log.lock().unwrap();
            log.stopped = true;
            assert!(!log.stop_panics, "the agent handle panicked");
            (log.stop_delay, log.stop_fails)
        };
        tokio::time::sleep(delay).await;
        if fails {
            return Err(io::Error::other("cannot stop"));
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct FakeLauncher {
    agents: Mutex<VecDeque<(FakeAgent, Arc<Mutex<HandleLog>>)>>,
}

impl FakeLauncher {
    pub(crate) fn prepare(&self, agent: FakeAgent) -> Arc<Mutex<HandleLog>> {
        let log = Arc::new(Mutex::new(HandleLog::default()));
        self.agents.lock().unwrap().push_back((agent, log.clone()));
        log
    }
}

impl AgentLauncher for Arc<FakeLauncher> {
    type Handle = FakeHandle;

    async fn launch(
        &self,
        command: &CommandSpec,
    ) -> io::Result<(DynConnectTo<Client>, FakeHandle)> {
        let prepared = self.agents.lock().unwrap().pop_front();
        let (agent, log) = prepared.ok_or_else(|| io::Error::other("agent not found"))?;
        log.lock().unwrap().launched = Some(command.clone());
        Ok((agent.connect(), FakeHandle { log }))
    }
}
