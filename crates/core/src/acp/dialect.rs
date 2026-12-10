use std::fmt::Debug;

use agent_client_protocol::v1::schema::Meta;

use crate::agent::{AgentEvent, UserPrompt};

pub trait Dialect: Debug + Send + Sync {
    fn read_prompt(&self, raw: &str) -> UserPrompt {
        UserPrompt::plain(raw)
    }

    fn read_usage(&self, _meta: &Meta) -> Option<AgentEvent> {
        None
    }
}

#[derive(Debug)]
pub struct PlainDialect;

impl Dialect for PlainDialect {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_dialect_keeps_what_the_user_said() {
        assert_eq!(
            PlainDialect.read_prompt("[Request interrupted by user]ok"),
            UserPrompt::plain("[Request interrupted by user]ok")
        );
    }

    #[test]
    fn a_plain_dialect_reads_no_quota() {
        let meta = serde_json::from_value(serde_json::json!({"_claude/rateLimit": {}})).unwrap();
        assert_eq!(PlainDialect.read_usage(&meta), None);
    }
}
