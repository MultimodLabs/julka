use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum AgentCommand {
    SendPrompt(String),
    ResolvePermission {
        request_id: String,
        decision: PermissionDecision,
    },
    RejectRequest {
        request_id: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum PermissionDecision {
    Allow { input: Value },
    Deny { message: String },
}
