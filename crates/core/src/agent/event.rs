use serde_json::Value;

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(
        tag = "type",
        rename_all = "snake_case",
        rename_all_fields = "camelCase"
    )
)]
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    SessionStarted {
        session_id: String,
        model: String,
        models: Vec<ModelChoice>,
    },
    StateChanged {
        state: AgentState,
    },
    AssistantText {
        text: String,
    },
    UserText {
        text: String,
        interrupted: bool,
        pastes: Vec<Paste>,
    },
    ToolCall {
        id: String,
        name: String,
        #[cfg_attr(feature = "bindings", specta(type = specta_typescript::Unknown))]
        input: Value,
    },
    PermissionRequested {
        request_id: String,
        tool_call_id: Option<String>,
        tool_name: Option<String>,
        #[cfg_attr(feature = "bindings", specta(type = specta_typescript::Unknown))]
        input: Value,
        description: Option<String>,
    },
    RequestCancelled {
        request_id: String,
    },
    ToolResult {
        tool_call_id: String,
        output: String,
        is_error: bool,
    },
    Quota {
        windows: Vec<QuotaWindow>,
    },
    ModelChanged {
        model: String,
    },
    PromptCompleted {
        outcome: PromptOutcome,
        cost_usd: Option<f64>,
    },
}

#[cfg_attr(feature = "bindings", derive(serde::Serialize, specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub id: String,
    pub name: String,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(
        tag = "type",
        rename_all = "snake_case",
        rename_all_fields = "camelCase"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptOutcome {
    Completed,
    Cancelled,
    Failed {
        reason: FailureReason,
        message: Option<String>,
    },
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(tag = "type", rename_all = "snake_case")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureReason {
    MaxTurns,
    Execution,
    Api,
    Other { detail: String },
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq)]
pub struct QuotaWindow {
    pub period: QuotaPeriod,
    pub used_fraction: Option<f64>,
    #[cfg_attr(feature = "bindings", specta(type = specta_typescript::Number))]
    pub resets_at_epoch_seconds: i64,
    pub status: QuotaStatus,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(tag = "type", rename_all = "snake_case")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaPeriod {
    FiveHours,
    SevenDays,
    Other { detail: String },
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "snake_case")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaStatus {
    Allowed,
    NearLimit,
    Exhausted,
    Unknown,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "snake_case")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState {
    Working,
    WaitingForUser,
    Idle,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paste {
    pub content: String,
    pub lines: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPrompt {
    pub text: String,
    pub interrupted: bool,
    pub pastes: Vec<Paste>,
}

impl UserPrompt {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            interrupted: false,
            pastes: Vec::new(),
        }
    }
}

impl From<UserPrompt> for AgentEvent {
    fn from(prompt: UserPrompt) -> Self {
        Self::UserText {
            text: prompt.text,
            interrupted: prompt.interrupted,
            pastes: prompt.pastes,
        }
    }
}
