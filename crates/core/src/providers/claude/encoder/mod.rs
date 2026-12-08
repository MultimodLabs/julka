use serde_json::{Value, json};

use crate::agent::{AgentCommand, PermissionDecision};

pub struct ClaudeStreamEncoder;

impl ClaudeStreamEncoder {
    pub fn encode(&self, command: &AgentCommand) -> String {
        match command {
            AgentCommand::SendPrompt(text) => user_message(text),
            AgentCommand::ResolvePermission {
                request_id,
                decision,
            } => permission_response(request_id, decision),
            AgentCommand::RejectRequest { request_id, reason } => request_error(request_id, reason),
        }
        .to_string()
    }
}

fn user_message(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

fn permission_response(request_id: &str, decision: &PermissionDecision) -> Value {
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": behavior(decision)}
    })
}

fn request_error(request_id: &str, reason: &str) -> Value {
    json!({
        "type": "control_response",
        "response": {"subtype": "error", "request_id": request_id, "error": reason}
    })
}

fn behavior(decision: &PermissionDecision) -> Value {
    match decision {
        PermissionDecision::Allow { input } => json!({"behavior": "allow", "updatedInput": input}),
        PermissionDecision::Deny { message } => json!({"behavior": "deny", "message": message}),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::ClaudeStreamEncoder;
    use crate::agent::{AgentCommand, PermissionDecision};

    fn encoded(command: AgentCommand) -> Value {
        serde_json::from_str(&ClaudeStreamEncoder.encode(&command)).unwrap()
    }

    #[test]
    fn a_prompt_is_sent_as_a_user_message() {
        assert_eq!(
            encoded(AgentCommand::SendPrompt("Fix the build".into())),
            json!({"type": "user", "message": {"role": "user", "content": "Fix the build"}})
        );
    }

    #[test]
    fn an_allowed_permission_answers_with_the_input_to_run() {
        let command = AgentCommand::ResolvePermission {
            request_id: "r1".into(),
            decision: PermissionDecision::Allow {
                input: json!({"command": "touch created.txt"}),
            },
        };

        assert_eq!(
            encoded(command),
            json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": "r1",
                "response": {"behavior": "allow", "updatedInput": {"command": "touch created.txt"}}
            }})
        );
    }

    #[test]
    fn a_denied_permission_answers_with_the_reason() {
        let command = AgentCommand::ResolvePermission {
            request_id: "r1".into(),
            decision: PermissionDecision::Deny {
                message: "Not in this repo".into(),
            },
        };

        assert_eq!(
            encoded(command),
            json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": "r1",
                "response": {"behavior": "deny", "message": "Not in this repo"}
            }})
        );
    }

    #[test]
    fn an_encoded_command_fits_on_one_line() {
        let line = ClaudeStreamEncoder.encode(&AgentCommand::SendPrompt("first\nsecond".into()));
        assert!(!line.contains('\n'));
    }

    #[test]
    fn a_rejected_request_answers_with_an_error() {
        let command = AgentCommand::RejectRequest {
            request_id: "r2".into(),
            reason: "Julka does not handle hook_callback requests".into(),
        };

        assert_eq!(
            encoded(command),
            json!({"type": "control_response", "response": {
                "subtype": "error", "request_id": "r2",
                "error": "Julka does not handle hook_callback requests"
            }})
        );
    }
}
