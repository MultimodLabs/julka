use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use agent_client_protocol::v1::schema::{
    ContentBlock, ContentChunk, SessionUpdate, StopReason, ToolCall, ToolCallContent,
    ToolCallStatus, ToolCallUpdate, UsageUpdate,
};
use serde_json::Value;

use crate::acp::{Dialect, PlainDialect};
use crate::agent::{AgentEvent, FailureReason, PromptOutcome};

#[derive(Debug)]
pub struct UpdateTranslator {
    dialect: Arc<dyn Dialect>,
    open_tool_calls: HashMap<String, OpenToolCall>,
    finished_tool_calls: HashSet<String>,
    session_cost_usd: Option<f64>,
    billed_cost_usd: f64,
}

#[derive(Debug)]
struct OpenToolCall {
    name: Option<String>,
    title: String,
    announced: bool,
}

impl OpenToolCall {
    fn label(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.title.clone())
    }
}

impl Default for UpdateTranslator {
    fn default() -> Self {
        Self::reading(Arc::new(PlainDialect))
    }
}

impl UpdateTranslator {
    pub fn reading(dialect: Arc<dyn Dialect>) -> Self {
        Self {
            dialect,
            open_tool_calls: HashMap::new(),
            finished_tool_calls: HashSet::new(),
            session_cost_usd: None,
            billed_cost_usd: 0.0,
        }
    }

    pub fn translate(&mut self, update: SessionUpdate) -> Vec<AgentEvent> {
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => text_of(chunk)
                .map(|text| AgentEvent::AssistantText { text })
                .into_iter()
                .collect(),
            SessionUpdate::UserMessageChunk(chunk) => text_of(chunk)
                .map(|text| AgentEvent::from(self.dialect.read_prompt(&text)))
                .into_iter()
                .collect(),
            SessionUpdate::ToolCall(call) => self.started(call),
            SessionUpdate::ToolCallUpdate(update) => self.updated(update),
            SessionUpdate::UsageUpdate(usage) => self.used(usage),
            _ => Vec::new(),
        }
    }

    pub fn start_turn(&mut self) {
        if let Some(earlier) = self.session_cost_usd.take() {
            self.billed_cost_usd = earlier;
        }
    }

    pub fn finish_turn(&mut self, stop_reason: StopReason) -> AgentEvent {
        self.end_turn(outcome_of(stop_reason))
    }

    pub fn fail_turn(&mut self, message: String) -> AgentEvent {
        self.end_turn(PromptOutcome::Failed {
            reason: FailureReason::Api,
            message: Some(message),
        })
    }

    fn end_turn(&mut self, outcome: PromptOutcome) -> AgentEvent {
        self.open_tool_calls.clear();
        AgentEvent::PromptCompleted {
            outcome,
            cost_usd: self.bill_turn(),
        }
    }

    fn bill_turn(&mut self) -> Option<f64> {
        let session_cost = self.session_cost_usd.take()?;
        let since_last_turn = session_cost - self.billed_cost_usd;
        let turn_cost = if since_last_turn < 0.0 {
            session_cost
        } else {
            since_last_turn
        };
        self.billed_cost_usd = session_cost;
        Some(turn_cost)
    }

    fn used(&mut self, usage: UsageUpdate) -> Vec<AgentEvent> {
        if let Some(cost) = usage.cost.filter(|cost| cost.currency == "USD") {
            self.session_cost_usd = Some(cost.amount);
        }
        usage
            .meta
            .and_then(|meta| self.dialect.read_usage(&meta))
            .into_iter()
            .collect()
    }

    fn started(&mut self, call: ToolCall) -> Vec<AgentEvent> {
        let id = call.tool_call_id.to_string();
        let open = OpenToolCall {
            name: call.name,
            title: call.title,
            announced: true,
        };
        let announced = AgentEvent::ToolCall {
            id: id.clone(),
            name: open.label(),
            input: call.raw_input.unwrap_or(Value::Null),
        };
        match finished(Some(call.status)) {
            Some(failed) => {
                self.close(&id);
                vec![announced, result(id, call.content, call.raw_output, failed)]
            }
            None => {
                self.open_tool_calls.insert(id, open);
                vec![announced]
            }
        }
    }

    fn updated(&mut self, update: ToolCallUpdate) -> Vec<AgentEvent> {
        let id = update.tool_call_id.to_string();
        if self.finished_tool_calls.contains(&id) {
            return Vec::new();
        }
        let fields = update.fields;
        let open = self
            .open_tool_calls
            .entry(id.clone())
            .or_insert(OpenToolCall {
                name: None,
                title: id.clone(),
                announced: false,
            });
        open.name = fields.name.or(open.name.take());
        open.title = fields.title.unwrap_or(open.title.clone());
        let status = finished(fields.status);
        let input = match (fields.raw_input, open.announced, status) {
            (None, false, Some(_)) => Some(Value::Null),
            (input, _, _) => input,
        };
        let mut events: Vec<AgentEvent> = input
            .map(|input| AgentEvent::ToolCall {
                id: id.clone(),
                name: open.label(),
                input,
            })
            .into_iter()
            .collect();
        open.announced |= !events.is_empty();
        if let Some(failed) = status {
            self.close(&id);
            events.push(result(id, fields.content, fields.raw_output, failed));
        }
        events
    }

    fn close(&mut self, id: &str) {
        self.open_tool_calls.remove(id);
        self.finished_tool_calls.insert(id.to_owned());
    }
}

fn outcome_of(stop_reason: StopReason) -> PromptOutcome {
    match stop_reason {
        StopReason::EndTurn => PromptOutcome::Completed,
        StopReason::Cancelled => PromptOutcome::Cancelled,
        failure => PromptOutcome::Failed {
            reason: failure_reason(failure),
            message: explanation(failure).map(str::to_owned),
        },
    }
}

fn failure_reason(stop_reason: StopReason) -> FailureReason {
    match stop_reason {
        StopReason::MaxTurnRequests => FailureReason::MaxTurns,
        other => FailureReason::Other {
            detail: wire_name(other),
        },
    }
}

fn explanation(stop_reason: StopReason) -> Option<&'static str> {
    match stop_reason {
        StopReason::MaxTokens => Some("The answer reached the token limit."),
        StopReason::Refusal => {
            Some("The agent refused this prompt. It is left out of the conversation.")
        }
        _ => None,
    }
}

fn wire_name(stop_reason: StopReason) -> String {
    serde_json::to_value(stop_reason)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn finished(status: Option<ToolCallStatus>) -> Option<bool> {
    match status? {
        ToolCallStatus::Completed => Some(false),
        ToolCallStatus::Failed => Some(true),
        _ => None,
    }
}

fn result(
    tool_call_id: String,
    content: impl Into<Option<Vec<ToolCallContent>>>,
    raw_output: Option<Value>,
    is_error: bool,
) -> AgentEvent {
    AgentEvent::ToolResult {
        tool_call_id,
        output: output_of(content.into(), raw_output),
        is_error,
    }
}

fn text_of(chunk: ContentChunk) -> Option<String> {
    match chunk.content {
        ContentBlock::Text(text) => Some(text.text),
        _ => None,
    }
}

fn output_of(content: Option<Vec<ToolCallContent>>, raw_output: Option<Value>) -> String {
    let texts: Vec<String> = content
        .unwrap_or_default()
        .into_iter()
        .filter_map(content_text)
        .collect();
    if !texts.is_empty() {
        return texts.join("\n");
    }
    match raw_output {
        Some(Value::String(text)) => text,
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

fn content_text(content: ToolCallContent) -> Option<String> {
    match content {
        ToolCallContent::Content(content) => match content.content {
            ContentBlock::Text(text) => Some(text.text),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::agent::FailureReason;
    use crate::agent::UserPrompt;

    fn update(wire: Value) -> SessionUpdate {
        serde_json::from_value(wire).unwrap()
    }

    fn translated(updates: Vec<Value>) -> Vec<AgentEvent> {
        let mut translator = UpdateTranslator::default();
        updates
            .into_iter()
            .flat_map(|wire| translator.translate(update(wire)))
            .collect()
    }

    fn tool_call(input: Value) -> AgentEvent {
        AgentEvent::ToolCall {
            id: "t1".into(),
            name: "Write".into(),
            input,
        }
    }

    const STARTED: fn() -> Value = || json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "name": "Write", "title": "Preparing file", "rawInput": {}});

    #[test]
    fn text_from_the_agent_is_shown() {
        assert_eq!(
            translated(vec![
                json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Done."}})
            ]),
            vec![AgentEvent::AssistantText {
                text: "Done.".into()
            }]
        );
    }

    #[test]
    fn what_the_user_said_in_an_earlier_turn_is_shown() {
        assert_eq!(
            translated(vec![
                json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "Fix the build"}})
            ]),
            vec![AgentEvent::from(UserPrompt::plain("Fix the build"))]
        );
    }

    #[derive(Debug)]
    struct Marking;

    impl Dialect for Marking {
        fn read_prompt(&self, raw: &str) -> UserPrompt {
            UserPrompt {
                interrupted: true,
                ..UserPrompt::plain(raw)
            }
        }

        fn read_usage(&self, _meta: &serde_json::Map<String, Value>) -> Option<AgentEvent> {
            Some(AgentEvent::Quota { windows: vec![] })
        }
    }

    fn translated_by_marking(update: Value) -> Vec<AgentEvent> {
        UpdateTranslator::reading(Arc::new(Marking))
            .translate(serde_json::from_value(update).unwrap())
    }

    #[test]
    fn what_the_user_said_is_read_by_the_dialect_of_the_agent() {
        assert_eq!(
            translated_by_marking(
                json!({"sessionUpdate": "user_message_chunk", "content": {"type": "text", "text": "ok"}})
            ),
            vec![AgentEvent::UserText {
                text: "ok".into(),
                interrupted: true,
                pastes: Vec::new()
            }]
        );
    }

    #[test]
    fn usage_metadata_is_read_by_the_dialect_of_the_agent() {
        assert_eq!(
            translated_by_marking(
                json!({"sessionUpdate": "usage_update", "used": 1, "size": 10, "_meta": {"anything": 1}})
            ),
            vec![AgentEvent::Quota { windows: vec![] }]
        );
    }

    #[test]
    fn content_from_the_user_that_is_not_text_is_ignored() {
        assert_eq!(
            translated(vec![
                json!({"sessionUpdate": "user_message_chunk", "content": {"type": "image", "data": "", "mimeType": "image/png"}})
            ]),
            vec![]
        );
    }

    #[test]
    fn content_from_the_agent_that_is_not_text_is_ignored() {
        assert_eq!(
            translated(vec![
                json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "image", "data": "", "mimeType": "image/png"}})
            ]),
            vec![]
        );
    }

    #[test]
    fn a_tool_call_is_shown_with_its_input() {
        assert_eq!(translated(vec![STARTED()]), vec![tool_call(json!({}))]);
    }

    #[test]
    fn a_tool_call_without_a_name_is_shown_with_its_title() {
        let untitled =
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run tests"});

        assert_eq!(
            translated(vec![untitled]),
            vec![AgentEvent::ToolCall {
                id: "t1".into(),
                name: "Run tests".into(),
                input: Value::Null,
            }]
        );
    }

    #[test]
    fn a_tool_call_whose_input_arrives_later_is_shown_again_with_it() {
        let input = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "rawInput": {"file_path": "/repo/a.txt"}});

        assert_eq!(
            translated(vec![STARTED(), input]),
            vec![
                tool_call(json!({})),
                tool_call(json!({"file_path": "/repo/a.txt"}))
            ]
        );
    }

    #[test]
    fn an_update_for_a_tool_call_never_announced_is_shown_under_its_title() {
        let orphan = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "title": "Read a.txt", "rawInput": {"file": "a.txt"}});

        assert_eq!(
            translated(vec![orphan]),
            vec![AgentEvent::ToolCall {
                id: "t9".into(),
                name: "Read a.txt".into(),
                input: json!({"file": "a.txt"}),
            }]
        );
    }

    #[test]
    fn an_update_for_an_unknown_tool_call_without_a_title_is_shown_under_its_id() {
        let orphan =
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "rawInput": {}});

        assert_eq!(
            translated(vec![orphan]),
            vec![AgentEvent::ToolCall {
                id: "t9".into(),
                name: "t9".into(),
                input: json!({}),
            }]
        );
    }

    #[test]
    fn a_finished_tool_call_without_text_content_falls_back_to_its_raw_output() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "content": [
                {"type": "content", "content": {"type": "image", "data": "", "mimeType": "image/png"}},
                {"type": "diff", "path": "/repo/a.txt", "oldText": null, "newText": "acp"}
            ],
            "rawOutput": "Written"});

        assert_eq!(
            translated(vec![STARTED(), done])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "Written".into(),
                is_error: false,
            }
        );
    }

    #[test]
    fn a_tool_call_announced_as_finished_also_gives_its_output() {
        let instant = json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "name": "Write", "title": "Write a.txt",
            "rawInput": {}, "status": "failed", "rawOutput": "Denied"});

        assert_eq!(
            translated(vec![instant]),
            vec![
                tool_call(json!({})),
                AgentEvent::ToolResult {
                    tool_call_id: "t1".into(),
                    output: "Denied".into(),
                    is_error: true,
                }
            ]
        );
    }

    #[test]
    fn the_last_input_of_a_tool_call_is_shown_before_its_output() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "rawInput": {"command": "cargo test"}, "rawOutput": "ok"});

        assert_eq!(
            translated(vec![STARTED(), done])[1..],
            [
                tool_call(json!({"command": "cargo test"})),
                AgentEvent::ToolResult {
                    tool_call_id: "t1".into(),
                    output: "ok".into(),
                    is_error: false,
                }
            ]
        );
    }

    #[test]
    fn a_tool_call_without_a_name_follows_its_latest_title() {
        let untitled =
            json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Terminal"});
        let titled = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "Run cargo test", "rawInput": {"command": "cargo test"}});

        assert_eq!(
            translated(vec![untitled, titled])[1],
            AgentEvent::ToolCall {
                id: "t1".into(),
                name: "Run cargo test".into(),
                input: json!({"command": "cargo test"}),
            }
        );
    }

    #[test]
    fn tool_calls_left_open_are_forgotten_when_the_turn_ends() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(STARTED()));

        translator.finish_turn(StopReason::EndTurn);

        assert_eq!(
            translator.translate(update(
                json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "rawInput": {}})
            )),
            vec![AgentEvent::ToolCall {
                id: "t1".into(),
                name: "t1".into(),
                input: json!({}),
            }]
        );
    }

    #[test]
    fn a_finished_tool_call_stays_finished_after_the_turn_ends() {
        let mut translator = UpdateTranslator::default();
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": "ok"});
        translator.translate(update(STARTED()));
        translator.translate(update(done.clone()));
        translator.finish_turn(StopReason::EndTurn);

        assert_eq!(translator.translate(update(done)), vec![]);
    }

    #[test]
    fn a_tool_call_never_announced_that_finishes_is_shown_before_its_output() {
        let orphan = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "completed", "rawOutput": "ok"});

        assert_eq!(
            translated(vec![orphan]),
            vec![
                AgentEvent::ToolCall {
                    id: "t9".into(),
                    name: "t9".into(),
                    input: Value::Null,
                },
                AgentEvent::ToolResult {
                    tool_call_id: "t9".into(),
                    output: "ok".into(),
                    is_error: false,
                }
            ]
        );
    }

    #[test]
    fn a_tool_call_announced_again_as_finished_ignores_later_updates() {
        let finished = json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Write a.txt", "status": "completed"});
        let late = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawInput": {}, "rawOutput": "again"});

        assert_eq!(translated(vec![STARTED(), finished, late]).len(), 3);
    }

    #[test]
    fn a_finished_tool_call_ignores_later_updates() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": "ok"});

        assert_eq!(translated(vec![STARTED(), done.clone(), done]).len(), 2);
    }

    #[test]
    fn a_tool_call_first_seen_without_details_is_shown_before_its_output() {
        let progress = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "in_progress"});
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "completed", "rawOutput": "ok"});

        assert_eq!(
            translated(vec![progress, done]),
            vec![
                AgentEvent::ToolCall {
                    id: "t9".into(),
                    name: "t9".into(),
                    input: Value::Null,
                },
                AgentEvent::ToolResult {
                    tool_call_id: "t9".into(),
                    output: "ok".into(),
                    is_error: false,
                }
            ]
        );
    }

    #[test]
    fn an_update_that_changes_nothing_shown_is_ignored() {
        let progress = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress"});

        assert_eq!(
            translated(vec![STARTED(), progress]),
            vec![tool_call(json!({}))]
        );
    }

    #[test]
    fn a_finished_tool_call_gives_its_output() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": "File created"});

        assert_eq!(
            translated(vec![STARTED(), done])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "File created".into(),
                is_error: false,
            }
        );
    }

    #[test]
    fn a_failed_tool_call_gives_its_error() {
        let failed = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "failed", "rawOutput": "No such file"});

        assert_eq!(
            translated(vec![STARTED(), failed])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "No such file".into(),
                is_error: true,
            }
        );
    }

    #[test]
    fn the_text_content_of_a_finished_tool_call_is_preferred_to_its_raw_output() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "content": [{"type": "content", "content": {"type": "text", "text": "line 1"}}, {"type": "content", "content": {"type": "text", "text": "line 2"}}],
            "rawOutput": {"ignored": true}});

        assert_eq!(
            translated(vec![STARTED(), done])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "line 1\nline 2".into(),
                is_error: false,
            }
        );
    }

    #[test]
    fn a_raw_output_that_is_not_text_is_shown_as_json() {
        let done = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": {"exitCode": 0}});

        assert_eq!(
            translated(vec![STARTED(), done])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: r#"{"exitCode":0}"#.into(),
                is_error: false,
            }
        );
    }

    #[test]
    fn a_finished_tool_call_without_output_gives_an_empty_result() {
        let done =
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"});

        assert_eq!(
            translated(vec![STARTED(), done])[1],
            AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: String::new(),
                is_error: false,
            }
        );
    }

    fn finished_after(updates: Vec<Value>, stop_reason: StopReason) -> AgentEvent {
        let mut translator = UpdateTranslator::default();
        for wire in updates {
            translator.translate(update(wire));
        }
        translator.finish_turn(stop_reason)
    }

    fn usage_costing(amount: f64, currency: &str) -> Value {
        json!({"sessionUpdate": "usage_update", "used": 1, "size": 10, "cost": {"amount": amount, "currency": currency}})
    }

    fn failed(detail: &str, message: &str) -> PromptOutcome {
        PromptOutcome::Failed {
            reason: FailureReason::Other {
                detail: detail.into(),
            },
            message: Some(message.into()),
        }
    }

    #[test]
    fn a_turn_that_ends_normally_is_completed_with_its_cost() {
        assert_eq!(
            finished_after(
                vec![usage_costing(0.01, "USD"), usage_costing(0.02, "USD")],
                StopReason::EndTurn
            ),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.02),
            }
        );
    }

    #[test]
    fn a_turn_costs_what_the_session_spent_since_the_previous_turn() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(usage_costing(0.25, "USD")));
        translator.finish_turn(StopReason::EndTurn);
        translator.translate(update(usage_costing(0.75, "USD")));

        assert_eq!(
            translator.finish_turn(StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.5),
            }
        );
    }

    #[test]
    fn a_session_cost_that_starts_over_is_counted_from_zero() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(usage_costing(0.5, "USD")));
        translator.finish_turn(StopReason::EndTurn);
        translator.translate(update(usage_costing(0.25, "USD")));

        assert_eq!(
            translator.finish_turn(StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.25),
            }
        );
    }

    #[test]
    fn a_turn_the_agent_fails_keeps_its_message_and_cost() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(usage_costing(0.01, "USD")));
        translator.translate(update(STARTED()));

        assert_eq!(
            translator.fail_turn("overloaded".into()),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Api,
                    message: Some("overloaded".into()),
                },
                cost_usd: Some(0.01),
            }
        );
        assert_eq!(
            translator.translate(update(STARTED())),
            vec![tool_call(json!({}))]
        );
    }

    #[test]
    fn the_cost_of_earlier_turns_is_not_billed_to_the_next_one() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(usage_costing(0.75, "USD")));
        translator.start_turn();
        translator.translate(update(usage_costing(1.0, "USD")));

        assert_eq!(
            translator.finish_turn(StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.25),
            }
        );
    }

    #[test]
    fn a_turn_without_cost_is_completed_without_one() {
        assert_eq!(
            finished_after(vec![], StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: None,
            }
        );
    }

    #[test]
    fn a_cost_in_another_currency_is_not_counted_in_dollars() {
        assert_eq!(
            finished_after(vec![usage_costing(0.01, "EUR")], StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: None,
            }
        );
    }

    #[test]
    fn a_turn_without_new_cost_after_a_paid_one_has_no_cost() {
        let mut translator = UpdateTranslator::default();
        translator.translate(update(usage_costing(0.01, "USD")));
        translator.finish_turn(StopReason::EndTurn);

        assert_eq!(
            translator.finish_turn(StopReason::EndTurn),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: None,
            }
        );
    }

    #[test]
    fn a_cancelled_turn_is_not_a_failure() {
        assert_eq!(
            finished_after(vec![usage_costing(0.01, "USD")], StopReason::Cancelled),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Cancelled,
                cost_usd: Some(0.01),
            }
        );
    }

    #[test]
    fn a_turn_stopped_by_its_request_limit_failed_on_max_turns() {
        assert_eq!(
            finished_after(vec![], StopReason::MaxTurnRequests),
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::MaxTurns,
                    message: None,
                },
                cost_usd: None,
            }
        );
    }

    #[test]
    fn a_turn_cut_by_the_token_limit_failed_and_says_so() {
        assert_eq!(
            finished_after(vec![], StopReason::MaxTokens),
            AgentEvent::PromptCompleted {
                outcome: failed("max_tokens", "The answer reached the token limit."),
                cost_usd: None,
            }
        );
    }

    #[test]
    fn a_refused_turn_failed_and_says_the_prompt_was_dropped() {
        assert_eq!(
            finished_after(vec![], StopReason::Refusal),
            AgentEvent::PromptCompleted {
                outcome: failed(
                    "refusal",
                    "The agent refused this prompt. It is left out of the conversation."
                ),
                cost_usd: None,
            }
        );
    }

    #[test]
    fn updates_that_julka_does_not_show_are_ignored() {
        assert_eq!(
            translated(vec![
                json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "hmm"}}),
                json!({"sessionUpdate": "session_info_update", "title": "Fix the build"}),
                json!({"sessionUpdate": "usage_update", "used": 1, "size": 10}),
                json!({"sessionUpdate": "usage_update", "used": 1, "size": 10, "_meta": {"_claude/model": "claude-haiku-5-5"}}),
                json!({"sessionUpdate": "available_commands_update", "availableCommands": []}),
                json!({"sessionUpdate": "current_mode_update", "currentModeId": "default"}),
            ]),
            vec![]
        );
    }

    const CLAUDE_WRITE_TURN: &str =
        include_str!("../../tests/fixtures/acp_claude_write_turn.jsonl");

    fn captured_stop_reason() -> StopReason {
        CLAUDE_WRITE_TURN
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find_map(|message| {
                serde_json::from_value(message["result"]["stopReason"].clone()).ok()
            })
            .unwrap()
    }

    fn captured_updates() -> Vec<SessionUpdate> {
        CLAUDE_WRITE_TURN
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|message| message["method"] == "session/update")
            .map(|message| {
                serde_json::from_value::<agent_client_protocol::v1::schema::SessionNotification>(
                    message["params"].clone(),
                )
                .unwrap()
                .update
            })
            .collect()
    }

    #[test]
    fn a_real_claude_turn_reads_as_a_tool_call_its_result_and_the_answer() {
        let mut translator = UpdateTranslator::default();
        let mut events: Vec<AgentEvent> = captured_updates()
            .into_iter()
            .flat_map(|update| translator.translate(update))
            .collect();
        events.push(translator.finish_turn(captured_stop_reason()));
        let tool_id = "toolu_01Far8SLk8kNMkuTZB7p8VmJ";
        let answer: String = events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::AssistantText { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();

        assert_eq!(
            events[0..4],
            [
                AgentEvent::ToolCall {
                    id: tool_id.into(),
                    name: "Write".into(),
                    input: json!({}),
                },
                AgentEvent::ToolCall {
                    id: tool_id.into(),
                    name: "Write".into(),
                    input: json!({"file_path": "/repo/proof.txt"}),
                },
                AgentEvent::ToolCall {
                    id: tool_id.into(),
                    name: "Write".into(),
                    input: json!({"file_path": "/repo/proof.txt", "content": "acp"}),
                },
                AgentEvent::ToolResult {
                    tool_call_id: tool_id.into(),
                    output: "File created successfully at: /repo/proof.txt (file state is current in your context \u{2014} no need to Read it back)".into(),
                    is_error: false,
                },
            ]
        );
        assert_eq!(answer, "Done. The file `/repo/proof.txt` contains `acp`.");
        assert_eq!(
            events.last(),
            Some(&AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.00648041),
            })
        );
        assert_eq!(events.len(), 13);
    }
}
