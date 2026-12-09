use julka_core::agent::{
    AgentEvent, AgentState, PromptOutcome, QuotaPeriod, QuotaStatus, QuotaWindow,
};
use julka_core::providers::claude::ClaudeStreamDecoder;
use serde_json::json;

const CAPTURE: &str = include_str!("fixtures/claude_stream.jsonl");

fn decode_capture() -> Vec<AgentEvent> {
    CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .collect()
}

#[test]
fn a_real_claude_session_decodes_into_the_expected_events() {
    let tool_call_id = "toolu_01DjQNPx2SqLkrRVR4QUomE1";

    assert_eq!(
        decode_capture(),
        vec![
            AgentEvent::StateChanged {
                state: AgentState::Working
            },
            AgentEvent::Quota {
                windows: vec![
                    QuotaWindow {
                        period: QuotaPeriod::FiveHours,
                        used_fraction: Some(0.04),
                        resets_at_epoch_seconds: 1796729400,
                        status: QuotaStatus::Allowed,
                    },
                    QuotaWindow {
                        period: QuotaPeriod::SevenDays,
                        used_fraction: Some(0.47),
                        resets_at_epoch_seconds: 1796839200,
                        status: QuotaStatus::Allowed,
                    },
                ]
            },
            AgentEvent::SessionStarted {
                session_id: "00000000-0000-0000-0000-000000000001".into(),
                model: "claude-haiku-5-5".into(),
            },
            AgentEvent::ToolCall {
                id: tool_call_id.into(),
                name: "Read".into(),
                input: json!({"file_path": "/repo/note.txt"}),
            },
            AgentEvent::ToolResult {
                tool_call_id: tool_call_id.into(),
                output: "1\thello\n2\t".into(),
                is_error: false,
            },
            AgentEvent::AssistantText {
                text: "Le contenu de `note.txt` est : **hello**".into()
            },
            AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.00373104),
            },
            AgentEvent::StateChanged {
                state: AgentState::Idle
            },
        ]
    );
}
