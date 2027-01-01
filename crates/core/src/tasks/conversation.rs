use std::path::PathBuf;

use crate::agent::ConversationKind;
use crate::tasks::{TaskError, TaskId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    pub task: TaskId,
    pub kind: ConversationKind,
    pub agent_conversation_id: String,
    pub working_dir: PathBuf,
}

pub trait ConversationRepository {
    fn of_task(&self, task: TaskId) -> Result<Vec<Conversation>, TaskError>;
}
