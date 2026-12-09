use serde_json::Value;

use crate::agent::{AgentEvent, FailureReason, PromptOutcome};
use crate::providers::DecodeError;

use super::json::required;

pub(super) fn prompt_completed(message: &Value) -> Result<AgentEvent, DecodeError> {
    Ok(AgentEvent::PromptCompleted {
        outcome: prompt_outcome(message, &required(message, "subtype", "result")?),
        cost_usd: message["total_cost_usd"].as_f64(),
    })
}

fn prompt_outcome(message: &Value, subtype: &str) -> PromptOutcome {
    if subtype == "success" && message["is_error"] != true {
        return PromptOutcome::Completed;
    }
    PromptOutcome::Failed {
        reason: failure_reason(subtype, message["terminal_reason"].as_str()),
        message: failure_message(message),
    }
}

fn failure_reason(subtype: &str, terminal_reason: Option<&str>) -> FailureReason {
    match (subtype, terminal_reason) {
        ("error_max_turns", _) | (_, Some("max_turns")) => FailureReason::MaxTurns,
        ("error_during_execution", _) => FailureReason::Execution,
        (_, Some("api_error")) => FailureReason::Api,
        ("success", reason) => FailureReason::Other {
            detail: reason.unwrap_or("unknown").to_owned(),
        },
        (other, _) => FailureReason::Other {
            detail: other.to_owned(),
        },
    }
}

fn failure_message(message: &Value) -> Option<String> {
    if let Some(result) = message["result"]
        .as_str()
        .filter(|text| !text.trim().is_empty())
    {
        return Some(result.to_owned());
    }
    let errors: Vec<&str> = message["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    (!errors.is_empty()).then(|| errors.join("\n"))
}

#[cfg(test)]
mod tests {
    use crate::agent::{AgentEvent, FailureReason, PromptOutcome};
    use crate::providers::claude::ClaudeStreamDecoder;
    use crate::providers::claude::decoder::test_support::missing;

    #[test]
    fn successful_result_completes_the_turn_with_its_cost() {
        let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"Done.","total_cost_usd":0.0037}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Completed,
                cost_usd: Some(0.0037),
            }])
        );
    }

    #[test]
    fn failed_result_keeps_the_reason_and_the_message() {
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"API Error: overloaded"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Execution,
                    message: Some("API Error: overloaded".into()),
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn turn_limit_failure_takes_its_message_from_the_errors() {
        let line = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":null,"errors":["Reached maximum number of turns (1)"]}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::MaxTurns,
                    message: Some("Reached maximum number of turns (1)".into()),
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn error_subtype_is_a_failure_even_without_the_error_flag() {
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":false}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Execution,
                    message: None,
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn api_error_on_a_success_subtype_is_an_api_failure() {
        let line = r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"api_error","result":"Credit balance too low"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Api,
                    message: Some("Credit balance too low".into()),
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn unknown_error_subtype_is_kept_as_the_reason() {
        let line = r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true,"terminal_reason":"budget"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Other {
                        detail: "error_max_budget_usd".into()
                    },
                    message: None,
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn error_flag_on_a_success_subtype_keeps_the_terminal_reason() {
        let line = r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"hook_blocked"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Other {
                        detail: "hook_blocked".into()
                    },
                    message: None,
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn error_flag_without_any_reason_is_an_unknown_failure() {
        let line = r#"{"type":"result","subtype":"success","is_error":true}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Other {
                        detail: "unknown".into()
                    },
                    message: None,
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn result_without_subtype_is_malformed() {
        let line = r#"{"type":"result","is_error":false}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("result", "subtype")
        );
    }

    #[test]
    fn empty_result_falls_back_to_the_errors() {
        let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,
            "result":"","errors":["Tool execution failed: ENOENT"]}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::Execution,
                    message: Some("Tool execution failed: ENOENT".into()),
                },
                cost_usd: None,
            }])
        );
    }

    #[test]
    fn turn_limit_reason_is_recognised_whatever_the_subtype() {
        let line = r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"max_turns"}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::PromptCompleted {
                outcome: PromptOutcome::Failed {
                    reason: FailureReason::MaxTurns,
                    message: None,
                },
                cost_usd: None,
            }])
        );
    }
}
