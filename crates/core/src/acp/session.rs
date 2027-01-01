use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use agent_client_protocol::v1::schema::{
    CancelNotification, PermissionOption, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SessionConfigId, SessionConfigValueId, SessionNotification,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse, StopReason,
};
use agent_client_protocol::v1::{ActiveSession, ConnectionTo, Dispatch, SessionMessage};
use agent_client_protocol::{
    Agent, Client, DynConnectTo, Error, Handled, Raw, Responder, UntypedMessage,
    is_connection_terminated, is_incoming_transport_closed, on_receive_notification,
};
use futures::FutureExt;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::acp::{
    Decision, HistoryTap, SessionSetup, UpdateTranslator, answer, chosen_model, open,
    permission_requested,
};
use crate::agent::DecodeError;
use crate::agent::registry::SessionRegistry;
use crate::agent::{
    AgentEvent, AgentState, ConversationLog, SessionChange, SessionId, SessionOrder, SessionUpdate,
    StartError,
};
use crate::process::AgentHandle;

type Refusal = Box<dyn std::error::Error + Send + Sync>;

pub(crate) type Opened = oneshot::Sender<Result<(), StartError>>;

pub(crate) struct SessionActor<H: AgentHandle> {
    pub(crate) id: SessionId,
    pub(crate) handle: H,
    pub(crate) conversations: Arc<dyn ConversationLog>,
    pub(crate) sessions: SessionRegistry,
    pub(crate) updates: UnboundedSender<SessionUpdate>,
    pub(crate) open_timeout: Duration,
}

enum Ending {
    NotOpened(String),
    Ended,
    Crashed(String),
}

enum Flow {
    Continue,
    Stop,
}

impl<H: AgentHandle> SessionActor<H> {
    pub(crate) async fn run(
        self,
        transport: DynConnectTo<Client>,
        setup: SessionSetup,
        mut orders: UnboundedReceiver<SessionOrder>,
        opened: Opened,
    ) {
        let publisher = Publisher {
            id: self.id,
            updates: self.updates.clone(),
            sessions: self.sessions.clone(),
        };
        let open_timeout = self.open_timeout;
        let sessions = self.sessions.clone();
        let conversations = self.conversations.clone();
        let mut opened = Some(opened);
        let tap = HistoryTap::default();
        let catching = tap.clone();
        let connection = Client
            .v1()
            .name("julka")
            .on_receive_notification(
                async move |message: UntypedMessage, agent| {
                    Ok(match catching.catch(message) {
                        None => Handled::Yes,
                        Some(message) => Handled::No {
                            message: (message, agent),
                            retry: false,
                        },
                    })
                },
                on_receive_notification!(),
            )
            .connect_with(transport, async |agent: ConnectionTo<Agent>| {
                let mut translator = UpdateTranslator::reading(setup.dialect.clone());
                let mut shown = |notification: SessionNotification| {
                    translator
                        .translate(notification.update)
                        .into_iter()
                        .for_each(|event| publisher.agent(event))
                };
                let opening = timeout(open_timeout, open(&agent, &setup, &tap, &mut shown));
                let session = tokio::select! {
                    opened = opening => match opened {
                        Ok(Ok(session)) => session,
                        Ok(Err(error)) => return Ok(Ending::NotOpened(error.to_string())),
                        Err(_) => {
                            return Ok(Ending::NotOpened("the agent did not answer in time".into()));
                        }
                    },
                    () = sessions.until_closing() => {
                        return Ok(Ending::NotOpened("Julka is quitting".into()));
                    }
                };
                let session_id = session.session.session_id().to_string();
                if let Err(reason) = record(conversations.as_ref(), &setup, &session_id) {
                    return Ok(Ending::NotOpened(reason));
                }
                publisher.agent(AgentEvent::SessionStarted {
                    session_id,
                    model: session.model.unwrap_or_default(),
                    models: session.models,
                });
                publisher.agent(AgentEvent::StateChanged {
                    state: AgentState::Idle,
                });
                let mut conversation =
                    Conversation::new(publisher.clone(), session.model_option, translator);
                let mut active = session.session;
                if session.replays_shown_history {
                    skip_replay(&mut active);
                } else {
                    conversation.replay(&mut active);
                }
                let _ = opened.take().map(|opened| opened.send(Ok(())));
                conversation.drive(&agent, active, &mut orders).await
            })
            .await;
        let ending = match (connection, opened.is_some()) {
            (Ok(ending), _) => ending,
            (Err(error), true) => Ending::NotOpened(error.to_string()),
            (Err(error), false) => Ending::Crashed(error.to_string()),
        };
        self.finish(ending, orders, opened, publisher).await;
    }

    async fn finish(
        mut self,
        ending: Ending,
        mut orders: UnboundedReceiver<SessionOrder>,
        opened: Option<Opened>,
        publisher: Publisher,
    ) {
        let stopped = self.handle.stop().await;
        let error_output = self.handle.error_output();
        let change = match (ending, stopped) {
            (Ending::NotOpened(reason), _) => {
                refuse_orders(&mut orders, &publisher, "the session did not open");
                self.sessions.release(self.id);
                let failure = StartError::Open {
                    reason,
                    error_output,
                };
                let _ = opened.map(|opened| opened.send(Err(failure)));
                return;
            }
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
        publisher.publish(change);
        refuse_orders(&mut orders, &publisher, "the session has ended");
        self.sessions.release(self.id);
    }
}

fn record(
    conversations: &dyn ConversationLog,
    setup: &SessionSetup,
    session_id: &str,
) -> Result<(), String> {
    setup.owner.map_or(Ok(()), |owner| {
        conversations
            .record(owner, session_id, &setup.cwd)
            .map_err(|error| format!("the conversation could not be saved: {error}"))
    })
}

fn skip_replay(session: &mut ActiveSession<'static, Agent>) {
    while let Some(Ok(_)) = session.read_update().now_or_never() {}
}

fn refuse_orders(
    orders: &mut UnboundedReceiver<SessionOrder>,
    publisher: &Publisher,
    reason: &str,
) {
    orders.close();
    std::iter::from_fn(|| orders.try_recv().ok())
        .filter(|order| *order != SessionOrder::Stop)
        .for_each(|order| {
            publisher.publish(SessionChange::OrderFailed {
                order,
                reason: reason.into(),
            })
        });
}

#[derive(Clone)]
struct Publisher {
    id: SessionId,
    updates: UnboundedSender<SessionUpdate>,
    sessions: SessionRegistry,
}

impl Publisher {
    fn publish(&self, change: SessionChange) {
        self.sessions.publish(self.id, change, &self.updates);
    }

    fn remember(&self, change: SessionChange) {
        self.sessions.record(self.id, change);
    }

    fn agent(&self, event: AgentEvent) {
        self.publish(SessionChange::Agent { event });
    }
}

struct PendingPermission {
    responder: Responder<RequestPermissionResponse, Raw>,
    options: Vec<PermissionOption>,
}

struct Conversation {
    publisher: Publisher,
    translator: UpdateTranslator,
    permissions: HashMap<String, PendingPermission>,
    working: bool,
    model_option: Option<SessionConfigId>,
    pending_model: Option<SessionOrder>,
    model_answers: UnboundedSender<ModelAnswer>,
    answered_models: UnboundedReceiver<ModelAnswer>,
}

impl Conversation {
    fn new(
        publisher: Publisher,
        model_option: Option<SessionConfigId>,
        translator: UpdateTranslator,
    ) -> Self {
        let (model_answers, answered_models) = unbounded_channel();
        Self {
            publisher,
            translator,
            permissions: HashMap::new(),
            working: false,
            model_option,
            pending_model: None,
            model_answers,
            answered_models,
        }
    }

    async fn drive(
        mut self,
        agent: &ConnectionTo<Agent>,
        session: ActiveSession<'static, Agent>,
        orders: &mut UnboundedReceiver<SessionOrder>,
    ) -> Result<Ending, Error> {
        let ending = self.converse(agent, session, orders).await;
        if let Some(order) = self.pending_model.take() {
            self.publisher.publish(SessionChange::OrderFailed {
                order,
                reason: "the session has ended".into(),
            });
        }
        ending
    }

    async fn converse(
        &mut self,
        agent: &ConnectionTo<Agent>,
        mut session: ActiveSession<'static, Agent>,
        orders: &mut UnboundedReceiver<SessionOrder>,
    ) -> Result<Ending, Error> {
        loop {
            tokio::select! {
                biased;
                Some(answer) = self.answered_models.recv() => self.model_answered(answer),
                message = session.read_update() => self.receive(message?),
                () = agent.incoming_closed() => return Ok(Ending::Crashed("the agent quit unexpectedly".into())),
                order = orders.recv() => {
                    let Some(order) = order else {
                        self.cancel_turn(agent, &session);
                        return Ok(Ending::Ended);
                    };
                    self.publisher.remember(SessionChange::Ordered {
                        order: order.clone(),
                    });
                    match self.carry_out(&order, agent, &mut session) {
                        Ok(Flow::Continue) => {}
                        Ok(Flow::Stop) => return Ok(Ending::Ended),
                        Err(refusal) => self.publisher.publish(SessionChange::OrderFailed {
                            order,
                            reason: refusal.to_string(),
                        }),
                    }
                }
            }
        }
    }

    fn replay(&mut self, session: &mut ActiveSession<'static, Agent>) {
        while let Some(Ok(message)) = session.read_update().now_or_never() {
            self.receive(message);
        }
    }

    fn receive(&mut self, message: SessionMessage) {
        match message {
            SessionMessage::Message(dispatch) => self.dispatch(dispatch),
            SessionMessage::PromptResponse(Ok(response)) => {
                let completed = self.translator.finish_turn(response.stop_reason);
                self.end_turn(completed);
            }
            SessionMessage::PromptResponse(Err(error)) if !connection_ended(&error) => {
                let failed = self.translator.fail_turn(error.message);
                self.end_turn(failed);
            }
            _ => {}
        }
    }

    fn dispatch(&mut self, dispatch: Dispatch) {
        let dispatch = match dispatch
            .into_raw()
            .into_notification::<SessionNotification>()
        {
            Ok(Ok(notification)) => {
                let events = self.translator.translate(notification.update);
                return events
                    .into_iter()
                    .for_each(|event| self.publisher.agent(event));
            }
            Ok(Err(other)) => other,
            Err(unreadable) => {
                let error = DecodeError::invalid_json(unreadable.to_string(), "session/update");
                return self.publisher.publish(SessionChange::Unreadable { error });
            }
        };
        match dispatch.into_request::<RequestPermissionRequest>() {
            Ok(Ok((request, responder))) => self.ask(request, responder),
            Ok(Err(agent_client_protocol::Dispatch::Request(_, responder))) => {
                let _ = responder.respond_with_error(Error::method_not_found());
            }
            _ => {}
        }
    }

    fn ask(
        &mut self,
        request: RequestPermissionRequest,
        responder: Responder<RequestPermissionResponse, Raw>,
    ) {
        let request_id = responder.id().to_string();
        let event = permission_requested(request_id.clone(), &request);
        self.permissions.insert(
            request_id,
            PendingPermission {
                responder,
                options: request.options,
            },
        );
        self.publisher.agent(event);
        self.publisher.agent(AgentEvent::StateChanged {
            state: AgentState::WaitingForUser,
        });
    }

    fn carry_out(
        &mut self,
        order: &SessionOrder,
        agent: &ConnectionTo<Agent>,
        session: &mut ActiveSession<'static, Agent>,
    ) -> Result<Flow, Refusal> {
        match order {
            SessionOrder::SendPrompt { text } => self.prompt(session, text),
            SessionOrder::Allow { request_id } => self.answer(request_id, Decision::Allow),
            SessionOrder::Deny { request_id, .. } => self.answer(request_id, Decision::Deny),
            SessionOrder::ChooseModel { model } => {
                self.choose_model(agent, session, order.clone(), model)
            }
            SessionOrder::Stop => {
                self.cancel_turn(agent, session);
                Ok(Flow::Stop)
            }
        }
    }

    fn choose_model(
        &mut self,
        agent: &ConnectionTo<Agent>,
        session: &ActiveSession<'static, Agent>,
        order: SessionOrder,
        model: &str,
    ) -> Result<Flow, Refusal> {
        if self.working {
            return Err("the agent is still working".into());
        }
        if self.pending_model.is_some() {
            return Err(CHANGING_MODEL.into());
        }
        let option = self
            .model_option
            .clone()
            .ok_or("this agent does not let Julka choose a model")?;
        let answers = self.model_answers.clone();
        let requested = model.to_owned();
        let pending = order.clone();
        let asked = agent
            .send_request(SetSessionConfigOptionRequest::new(
                session.session_id().clone(),
                option,
                SessionConfigValueId::new(requested.clone()),
            ))
            .on_receiving_result(async move |result| {
                let _ = answers.send(ModelAnswer {
                    order: pending,
                    requested,
                    result,
                });
                Ok(())
            });
        asked?;
        self.pending_model = Some(order);
        Ok(Flow::Continue)
    }

    fn model_answered(&mut self, answer: ModelAnswer) {
        self.pending_model = None;
        let chosen = answer
            .result
            .map(|response| chosen_model(&response.config_options));
        let refusal = match chosen {
            Ok(Some((option, model))) => {
                self.model_option = Some(option);
                self.publisher.agent(AgentEvent::ModelChanged {
                    model: model.clone(),
                });
                (model != answer.requested).then(|| format!("the agent kept {model}"))
            }
            Ok(None) => Some("the agent did not confirm the model".into()),
            Err(error) => Some(error.to_string()),
        };
        if let Some(reason) = refusal {
            self.publisher.publish(SessionChange::OrderFailed {
                order: answer.order,
                reason,
            });
        }
    }

    fn prompt(
        &mut self,
        session: &mut ActiveSession<'static, Agent>,
        text: &str,
    ) -> Result<Flow, Refusal> {
        if self.working {
            return Err("the agent is still working".into());
        }
        if self.pending_model.is_some() {
            return Err(CHANGING_MODEL.into());
        }
        self.translator.start_turn();
        session.send_prompt(text)?;
        self.working = true;
        self.publisher.agent(AgentEvent::StateChanged {
            state: AgentState::Working,
        });
        Ok(Flow::Continue)
    }

    fn answer(&mut self, request_id: &str, decision: Decision) -> Result<Flow, Refusal> {
        let pending = self
            .permissions
            .remove(request_id)
            .ok_or_else(|| format!("no pending request with id {request_id}"))?;
        let Some(response) = answer(&pending.options, decision) else {
            self.permissions.insert(request_id.to_owned(), pending);
            return Err("the agent offers no matching choice for this request".into());
        };
        pending.responder.respond(response)?;
        if self.permissions.is_empty() {
            self.publisher.agent(AgentEvent::StateChanged {
                state: AgentState::Working,
            });
        }
        Ok(Flow::Continue)
    }

    fn end_turn(&mut self, completed: AgentEvent) {
        self.cancel_permissions();
        self.working = false;
        self.publisher.agent(completed);
        self.publisher.agent(AgentEvent::StateChanged {
            state: AgentState::Idle,
        });
    }

    fn cancel_turn(
        &mut self,
        agent: &ConnectionTo<Agent>,
        session: &ActiveSession<'static, Agent>,
    ) {
        let _ = agent.send_notification(CancelNotification::new(session.session_id().clone()));
        if self.working {
            let cancelled = self.translator.finish_turn(StopReason::Cancelled);
            self.end_turn(cancelled);
        }
    }

    fn cancel_permissions(&mut self) {
        for (request_id, pending) in self.permissions.drain() {
            let _ = pending.responder.respond(RequestPermissionResponse::new(
                RequestPermissionOutcome::Cancelled,
            ));
            self.publisher
                .agent(AgentEvent::RequestCancelled { request_id });
        }
    }
}

const CHANGING_MODEL: &str = "the agent is changing its model";

struct ModelAnswer {
    order: SessionOrder,
    requested: String,
    result: Result<SetSessionConfigOptionResponse, Error>,
}

fn connection_ended(error: &Error) -> bool {
    is_incoming_transport_closed(error) || is_connection_terminated(error)
}
