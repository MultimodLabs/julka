use agent_client_protocol::v1::schema::Meta;

use crate::acp::Dialect;
use crate::agent::{AgentEvent, UserPrompt};
use crate::providers::claude::quota::quota;
use crate::providers::claude::transcript::read_prompt;

const RATE_LIMIT: &str = "_claude/rateLimit";

#[derive(Debug)]
pub struct ClaudeDialect;

impl Dialect for ClaudeDialect {
    fn read_prompt(&self, raw: &str) -> UserPrompt {
        read_prompt(raw)
    }

    fn read_usage(&self, meta: &Meta) -> Option<AgentEvent> {
        quota(meta.get(RATE_LIMIT)?)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::agent::{QuotaPeriod, QuotaStatus, QuotaWindow};

    fn meta(value: serde_json::Value) -> Meta {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn claude_markers_are_read_out_of_what_the_user_said() {
        assert!(
            ClaudeDialect
                .read_prompt("[Request interrupted by user]ok")
                .interrupted
        );
    }

    #[test]
    fn claude_rate_limits_give_the_quota() {
        let usage = meta(json!({"_claude/rateLimit": {"unifiedWindows": {"five_hour":
            {"utilization": 0.27, "resetsAt": 1796853000, "status": "allowed"}}}}));

        assert_eq!(
            ClaudeDialect.read_usage(&usage),
            Some(AgentEvent::Quota {
                windows: vec![QuotaWindow {
                    period: QuotaPeriod::FiveHours,
                    used_fraction: Some(0.27),
                    resets_at_epoch_seconds: 1796853000,
                    status: QuotaStatus::Allowed,
                }]
            })
        );
    }

    #[test]
    fn a_real_claude_usage_update_gives_the_quota() {
        let usage = include_str!("../../../tests/fixtures/acp_claude_write_turn.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .find_map(|message| {
                let update = &message["params"]["update"];
                (update["sessionUpdate"] == "usage_update").then(|| meta(update["_meta"].clone()))
            })
            .unwrap();

        assert!(matches!(
            ClaudeDialect.read_usage(&usage),
            Some(AgentEvent::Quota { .. })
        ));
    }

    #[test]
    fn usage_without_a_rate_limit_gives_no_quota() {
        assert_eq!(
            ClaudeDialect.read_usage(&meta(json!({"_claude/model": "haiku"}))),
            None
        );
    }
}
