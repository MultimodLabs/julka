use serde_json::Value;

use crate::agent::AgentEvent;
use crate::providers::DecodeError;

use super::json::{input_or_empty, required};

pub(super) fn control_request(message: &Value) -> Result<AgentEvent, DecodeError> {
    let request_id = required(message, "request_id", "control request")?;
    let request = &message["request"];
    match (request["subtype"].as_str(), request["tool_name"].as_str()) {
        (Some("can_use_tool"), Some(tool_name)) => Ok(AgentEvent::PermissionRequested {
            request_id,
            tool_call_id: request["tool_use_id"].as_str().map(str::to_owned),
            tool_name: tool_name.to_owned(),
            input: input_or_empty(&request["input"]),
            description: request["description"].as_str().map(str::to_owned),
        }),
        (kind, _) => Ok(AgentEvent::UnsupportedRequest {
            request_id,
            kind: kind.map(str::to_owned),
        }),
    }
}

pub(super) fn control_cancel_request(message: &Value) -> Result<AgentEvent, DecodeError> {
    Ok(AgentEvent::RequestCancelled {
        request_id: required(message, "request_id", "control cancel request")?,
    })
}

#[cfg(test)]
mod tests {
    use crate::agent::AgentEvent;
    use crate::providers::claude::ClaudeStreamDecoder;
    use crate::providers::claude::decoder::test_support::missing;

    #[test]
    fn permission_request_without_request_id_is_malformed() {
        let line =
            r#"{"type":"control_request","request":{"subtype":"can_use_tool","tool_name":"Bash"}}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("control request", "request_id")
        );
    }

    #[test]
    fn permission_request_without_tool_name_stays_answerable() {
        let line =
            r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool"}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::UnsupportedRequest {
                request_id: "r1".into(),
                kind: Some("can_use_tool".into()),
            }])
        );
    }

    #[test]
    fn permission_request_without_description_or_input_is_decoded() {
        let line = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash"}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PermissionRequested {
                request_id: "r1".into(),
                tool_call_id: None,
                tool_name: "Bash".into(),
                input: serde_json::json!({}),
                description: None,
            }])
        );
    }

    #[test]
    fn cancelled_control_request_cancels_the_pending_request() {
        let line = r#"{"type":"control_cancel_request","request_id":"r1"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::RequestCancelled {
                request_id: "r1".into()
            }])
        );
    }

    #[test]
    fn cancelled_control_request_without_request_id_is_malformed() {
        let line = r#"{"type":"control_cancel_request"}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("control cancel request", "request_id")
        );
    }

    #[test]
    fn unsupported_control_request_keeps_its_id_so_it_can_be_refused() {
        let line =
            r#"{"type":"control_request","request_id":"r2","request":{"subtype":"hook_callback"}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::UnsupportedRequest {
                request_id: "r2".into(),
                kind: Some("hook_callback".into()),
            }])
        );
    }

    #[test]
    fn control_request_without_subtype_is_unsupported_with_an_unknown_kind() {
        let line = r#"{"type":"control_request","request_id":"r3","request":{}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::UnsupportedRequest {
                request_id: "r3".into(),
                kind: None,
            }])
        );
    }
}
