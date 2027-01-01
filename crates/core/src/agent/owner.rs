use std::error::Error;
use std::path::Path;

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, serde::Deserialize, specta::Type)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TaskId(pub u32);

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "snake_case")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationKind {
    Build,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub task: TaskId,
    pub kind: ConversationKind,
}

pub type RecordError = Box<dyn Error + Send + Sync>;

pub trait ConversationLog: Send + Sync {
    fn record(
        &self,
        owner: Owner,
        agent_conversation_id: &str,
        working_dir: &Path,
    ) -> Result<(), RecordError>;
}
