use julka_core::agent::{AgentEvent, AgentState};
use julka_core::providers::claude::ClaudeStreamDecoder;
use serde_json::json;

const CAPTURE: &str = include_str!("fixtures/claude_permission.jsonl");

fn decode_capture() -> Vec<AgentEvent> {
    CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .collect()
}

#[test]
fn a_permission_request_says_which_tool_call_it_is_about() {
    let request = decode_capture()
        .into_iter()
        .find(|event| matches!(event, AgentEvent::PermissionRequested { .. }));

    assert_eq!(
        request,
        Some(AgentEvent::PermissionRequested {
            request_id: "a1c265b5-56be-4f60-9d0e-65431f37bf46".into(),
            tool_call_id: Some("toolu_01JgnuzNgd7SFaFSEN7GWErr".into()),
            tool_name: Some("Bash".into()),
            input: json!({
                "command": "touch created.txt",
                "description": "Create empty file created.txt in current directory"
            }),
            description: Some("Create empty file created.txt in current directory".into()),
        })
    );
}

#[test]
fn the_agent_waits_for_the_user_then_resumes_after_the_answer() {
    let states: Vec<AgentState> = decode_capture()
        .into_iter()
        .filter_map(|event| match event {
            AgentEvent::StateChanged { state } => Some(state),
            _ => None,
        })
        .collect();

    assert_eq!(
        states,
        vec![
            AgentState::Working,
            AgentState::WaitingForUser,
            AgentState::Working,
            AgentState::Idle
        ]
    );
}
