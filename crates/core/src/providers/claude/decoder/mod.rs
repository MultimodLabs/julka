mod control;
mod conversation;
mod json;
mod result;
mod system;

use serde_json::Value;

use crate::agent::AgentEvent;
use crate::providers::DecodeError;

use super::quota::quota;
use control::{control_cancel_request, control_request};
use conversation::{assistant_events, tool_results};
use result::prompt_completed;
use system::system_event;

pub struct ClaudeStreamDecoder;

impl ClaudeStreamDecoder {
    pub fn decode(&self, line: &str) -> Result<Vec<AgentEvent>, DecodeError> {
        if line.trim().is_empty() {
            return Ok(vec![]);
        }
        let message: Value = serde_json::from_str(line)
            .map_err(|error| DecodeError::invalid_json(error.to_string(), line))?;
        let events = events_of(&message)?;
        Ok(match message["parent_tool_use_id"].as_str() {
            Some(parent) => attach_to_subagent(parent, events),
            None => events,
        })
    }
}

fn events_of(message: &Value) -> Result<Vec<AgentEvent>, DecodeError> {
    match message["type"].as_str() {
        Some("system") => Ok(system_event(message)?.into_iter().collect()),
        Some("assistant") => assistant_events(message),
        Some("user") => tool_results(message),
        Some("rate_limit_event") => Ok(quota(&message["rate_limit_info"]).into_iter().collect()),
        Some("result") => Ok(vec![prompt_completed(message)?]),
        Some("control_request") => Ok(vec![control_request(message)?]),
        Some("control_cancel_request") => Ok(vec![control_cancel_request(message)?]),
        _ => Ok(vec![]),
    }
}

fn attach_to_subagent(parent_tool_call_id: &str, events: Vec<AgentEvent>) -> Vec<AgentEvent> {
    events
        .into_iter()
        .map(|event| AgentEvent::FromSubagent {
            parent_tool_call_id: parent_tool_call_id.to_owned(),
            event: Box::new(event),
        })
        .collect()
}

#[cfg(test)]
pub(super) mod test_support {
    use crate::agent::AgentEvent;
    use crate::providers::DecodeError;

    pub fn missing(
        element: &'static str,
        field: &'static str,
    ) -> Result<Vec<AgentEvent>, DecodeError> {
        Err(DecodeError::MissingField { element, field })
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::AgentEvent;
    use crate::providers::DecodeError;
    use crate::providers::claude::ClaudeStreamDecoder;

    #[test]
    fn unknown_message_type_is_ignored() {
        assert_eq!(
            ClaudeStreamDecoder.decode(r#"{"type":"stream_event"}"#),
            Ok(vec![])
        );
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(matches!(
            ClaudeStreamDecoder.decode("not json"),
            Err(DecodeError::InvalidJson { .. })
        ));
    }

    #[test]
    fn rate_limit_event_gives_the_quota() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.5,"resetsAt":1796729400,"status":"allowed"}}}}"#;

        assert!(matches!(
            ClaudeStreamDecoder.decode(line).as_deref(),
            Ok([AgentEvent::Quota { .. }])
        ));
    }

    #[test]
    fn rate_limit_event_without_a_usable_limit_gives_nothing() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{}}"#;

        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn empty_line_produces_no_event() {
        assert_eq!(ClaudeStreamDecoder.decode("  "), Ok(vec![]));
    }

    #[test]
    fn subagent_messages_stay_attached_to_the_tool_call_that_started_it() {
        let line = r#"{"type":"assistant","parent_tool_use_id":"task-1",
            "message":{"content":[{"type":"text","text":"Searching."}]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::FromSubagent {
                parent_tool_call_id: "task-1".into(),
                event: Box::new(AgentEvent::AssistantText {
                    text: "Searching.".into()
                }),
            }])
        );
    }

    #[test]
    fn a_line_with_one_malformed_block_is_rejected_as_a_whole() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"text","text":"Reading it."},
            {"type":"tool_use","name":"Read"}
        ]}}"#;

        assert!(ClaudeStreamDecoder.decode(line).is_err());
    }
}
