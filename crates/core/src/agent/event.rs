use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    SessionStarted {
        session_id: String,
        model: String,
    },
    StateChanged(AgentState),
    AssistantText(String),
    ToolCall {
        id: String,
        name: String,
        input: Value,
    },
    PermissionRequested {
        request_id: String,
        tool_call_id: Option<String>,
        tool_name: Option<String>,
        input: Value,
        description: Option<String>,
    },
    RequestCancelled {
        request_id: String,
    },
    UnsupportedRequest {
        request_id: String,
        kind: Option<String>,
    },
    ToolResult {
        tool_call_id: String,
        output: String,
        is_error: bool,
    },
    Quota(Vec<QuotaWindow>),
    FromSubagent {
        parent_tool_call_id: String,
        event: Box<AgentEvent>,
    },
    PromptCompleted {
        outcome: PromptOutcome,
        cost_usd: Option<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptOutcome {
    Completed,
    Failed {
        reason: FailureReason,
        message: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureReason {
    MaxTurns,
    Execution,
    Api,
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuotaWindow {
    pub period: QuotaPeriod,
    pub used_fraction: Option<f64>,
    pub resets_at_epoch_seconds: i64,
    pub status: QuotaStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaPeriod {
    FiveHours,
    SevenDays,
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaStatus {
    Allowed,
    NearLimit,
    Exhausted,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState {
    Working,
    WaitingForUser,
    Idle,
}
