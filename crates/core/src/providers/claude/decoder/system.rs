use serde_json::Value;

use crate::agent::{AgentEvent, AgentState};
use crate::providers::DecodeError;

use super::json::required;

pub(super) fn system_event(message: &Value) -> Result<Option<AgentEvent>, DecodeError> {
    match message["subtype"].as_str() {
        Some("init") => Ok(Some(AgentEvent::SessionStarted {
            session_id: required(message, "session_id", "init")?,
            model: required(message, "model", "init")?,
        })),
        Some("session_state_changed") => {
            Ok(session_state(&required(message, "state", "session state")?)
                .map(|state| AgentEvent::StateChanged { state }))
        }
        _ => Ok(None),
    }
}

fn session_state(state: &str) -> Option<AgentState> {
    match state {
        "running" => Some(AgentState::Working),
        "requires_action" => Some(AgentState::WaitingForUser),
        "idle" => Some(AgentState::Idle),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::{AgentEvent, AgentState};
    use crate::providers::claude::ClaudeStreamDecoder;
    use crate::providers::claude::decoder::test_support::missing;

    #[test]
    fn running_session_means_the_agent_is_working() {
        let line = r#"{"type":"system","subtype":"session_state_changed","state":"running"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::StateChanged {
                state: AgentState::Working
            }])
        );
    }

    #[test]
    fn idle_session_means_the_agent_is_idle() {
        let line = r#"{"type":"system","subtype":"session_state_changed","state":"idle"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::StateChanged {
                state: AgentState::Idle
            }])
        );
    }

    #[test]
    fn hook_message_is_ignored() {
        let line = r#"{"type":"system","subtype":"hook_started"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(events, Ok(vec![]));
    }

    #[test]
    fn unknown_session_state_is_ignored() {
        let line = r#"{"type":"system","subtype":"session_state_changed","state":"paused"}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn init_starts_the_session_with_its_id_and_model() {
        let line = r#"{"type":"system","subtype":"init","session_id":"s1","model":"claude-haiku-4-5","tools":["Read"]}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::SessionStarted {
                session_id: "s1".into(),
                model: "claude-haiku-4-5".into(),
            }])
        );
    }

    #[test]
    fn requires_action_means_the_agent_waits_for_the_user() {
        let line =
            r#"{"type":"system","subtype":"session_state_changed","state":"requires_action"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::StateChanged {
                state: AgentState::WaitingForUser
            }])
        );
    }

    #[test]
    fn init_without_session_id_is_malformed() {
        let line = r#"{"type":"system","subtype":"init","model":"m"}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("init", "session_id")
        );
    }

    #[test]
    fn init_without_model_is_malformed() {
        let line = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), missing("init", "model"));
    }

    #[test]
    fn session_state_change_without_state_is_malformed() {
        let line = r#"{"type":"system","subtype":"session_state_changed"}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("session state", "state")
        );
    }
}
