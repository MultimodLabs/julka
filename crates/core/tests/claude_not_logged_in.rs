use julka_core::agent::{AgentEvent, FailureReason, PromptOutcome};
use julka_core::providers::claude::ClaudeStreamDecoder;

const CAPTURE: &str = include_str!("fixtures/claude_not_logged_in.jsonl");

#[test]
fn an_account_that_is_not_logged_in_fails_with_an_api_error() {
    let completion = CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .find(|event| matches!(event, AgentEvent::PromptCompleted { .. }));

    assert!(matches!(
        completion,
        Some(AgentEvent::PromptCompleted {
            outcome: PromptOutcome::Failed {
                reason: FailureReason::Api,
                message: Some(message),
            },
            ..
        }) if message == "Not logged in · Please run /login"
    ));
}

#[test]
fn the_login_error_is_not_shown_as_an_agent_answer() {
    let agent_texts = CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .filter(|event| matches!(event, AgentEvent::AssistantText { .. }))
        .count();

    assert_eq!(agent_texts, 0);
}
