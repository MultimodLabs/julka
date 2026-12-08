use julka_core::agent::{AgentEvent, FailureReason, PromptOutcome};
use julka_core::providers::claude::ClaudeStreamDecoder;

const CAPTURE: &str = include_str!("fixtures/claude_failure.jsonl");

#[test]
fn a_session_stopped_by_the_turn_limit_fails_with_its_reason() {
    let completion = CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .find(|event| matches!(event, AgentEvent::PromptCompleted { .. }));

    assert_eq!(
        completion,
        Some(AgentEvent::PromptCompleted {
            outcome: PromptOutcome::Failed {
                reason: FailureReason::MaxTurns,
                message: Some("Reached maximum number of turns (1)".into()),
            },
            cost_usd: Some(0.005325900000000001),
        })
    );
}
