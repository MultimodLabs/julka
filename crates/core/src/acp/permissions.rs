use agent_client_protocol::v1::schema::{
    PermissionOption, PermissionOptionKind, RequestPermissionOutcome, RequestPermissionRequest,
    RequestPermissionResponse, SelectedPermissionOutcome,
};
use serde_json::Value;

use crate::agent::AgentEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

impl Decision {
    fn acceptable_kinds(self) -> &'static [PermissionOptionKind] {
        match self {
            Decision::Allow => &[PermissionOptionKind::AllowOnce],
            Decision::Deny => &[
                PermissionOptionKind::RejectOnce,
                PermissionOptionKind::RejectAlways,
            ],
        }
    }
}

pub fn permission_requested(request_id: String, request: &RequestPermissionRequest) -> AgentEvent {
    let tool_call = &request.tool_call;
    AgentEvent::PermissionRequested {
        request_id,
        tool_call_id: Some(tool_call.tool_call_id.to_string()),
        tool_name: tool_call.fields.name.clone(),
        input: tool_call.fields.raw_input.clone().unwrap_or(Value::Null),
        description: tool_call.fields.title.clone(),
    }
}

pub fn answer(
    options: &[PermissionOption],
    decision: Decision,
) -> Option<RequestPermissionResponse> {
    let chosen = decision
        .acceptable_kinds()
        .iter()
        .find_map(|kind| options.iter().find(|option| option.kind == *kind))?;
    Some(RequestPermissionResponse::new(
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
            chosen.option_id.clone(),
        )),
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const CLAUDE_WRITE_TURN: &str =
        include_str!("../../tests/fixtures/acp_claude_write_turn.jsonl");

    fn captured_request() -> RequestPermissionRequest {
        CLAUDE_WRITE_TURN
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|message| message["method"] == "session/request_permission")
            .map(|message| serde_json::from_value(message["params"].clone()).unwrap())
            .unwrap()
    }

    fn request(tool_call: Value) -> RequestPermissionRequest {
        serde_json::from_value(json!({"sessionId": "s1", "toolCall": tool_call, "options": []}))
            .unwrap()
    }

    fn option(id: &str, kind: PermissionOptionKind) -> PermissionOption {
        PermissionOption::new(id.to_owned(), id.to_owned(), kind)
    }

    fn selected(id: &str) -> RequestPermissionResponse {
        RequestPermissionResponse::new(RequestPermissionOutcome::Selected(
            SelectedPermissionOutcome::new(id.to_owned()),
        ))
    }

    fn claude_options() -> Vec<PermissionOption> {
        captured_request().options
    }

    #[test]
    fn a_real_claude_request_asks_for_the_tool_and_its_input() {
        assert_eq!(
            permission_requested("r1".into(), &captured_request()),
            AgentEvent::PermissionRequested {
                request_id: "r1".into(),
                tool_call_id: Some("toolu_01Far8SLk8kNMkuTZB7p8VmJ".into()),
                tool_name: Some("Write".into()),
                input: json!({"file_path": "/repo/proof.txt", "content": "acp"}),
                description: Some("Write /repo/proof.txt".into()),
            }
        );
    }

    #[test]
    fn a_request_without_details_asks_with_what_it_has() {
        assert_eq!(
            permission_requested("r1".into(), &request(json!({"toolCallId": "t1"}))),
            AgentEvent::PermissionRequested {
                request_id: "r1".into(),
                tool_call_id: Some("t1".into()),
                tool_name: None,
                input: Value::Null,
                description: None,
            }
        );
    }

    #[test]
    fn allowing_picks_the_option_that_allows_once() {
        assert_eq!(
            answer(&claude_options(), Decision::Allow),
            Some(selected("allow-once"))
        );
    }

    #[test]
    fn denying_picks_the_option_that_rejects_once() {
        assert_eq!(
            answer(&claude_options(), Decision::Deny),
            Some(selected("reject"))
        );
    }

    #[test]
    fn denying_rejects_always_when_the_agent_cannot_reject_once() {
        let options = [
            option("always", PermissionOptionKind::AllowAlways),
            option("never", PermissionOptionKind::RejectAlways),
        ];

        assert_eq!(answer(&options, Decision::Deny), Some(selected("never")));
    }

    #[test]
    fn allowing_never_widens_to_allowing_always() {
        let options = [option("always", PermissionOptionKind::AllowAlways)];

        assert_eq!(answer(&options, Decision::Allow), None);
    }

    #[test]
    fn denying_without_any_reject_option_has_no_answer() {
        let options = [option("once", PermissionOptionKind::AllowOnce)];

        assert_eq!(answer(&options, Decision::Deny), None);
    }
}
