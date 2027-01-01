use std::fmt;
use std::path::PathBuf;

use crate::forges::Ticket;
use crate::storage::StorageError;
use crate::tasks::{Stage, Task, TaskId};

pub trait TaskRepository {
    fn create(&self, project: &str, title: &str, objective: &str) -> Result<Task, TaskError>;
    fn import(&self, project: &str, ticket: &Ticket) -> Result<Task, TaskError>;
    fn find(&self, task: TaskId) -> Result<ProjectTask, TaskError>;
    fn list(&self, project: &str) -> Result<Vec<Task>, TaskError>;
    fn list_archived(&self, project: &str) -> Result<Vec<Task>, TaskError>;
    fn update(&self, task: TaskId, title: &str, objective: &str) -> Result<(), TaskError>;
    fn move_to(
        &self,
        task: TaskId,
        stage: Stage,
        above: Option<TaskId>,
        below: Option<TaskId>,
    ) -> Result<(), TaskError>;
    fn send_to(&self, task: TaskId, stage: Stage) -> Result<(), TaskError>;
    fn archive(&self, task: TaskId) -> Result<(), TaskError>;
    fn unarchive(&self, task: TaskId) -> Result<(), TaskError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTask {
    pub project: PathBuf,
    pub task: Task,
}

#[derive(Debug)]
pub enum TaskError {
    Storage(StorageError),
    UnknownProject(String),
    UnknownTask(TaskId),
    NeighboursOutOfOrder,
    MisplacedNeighbour(TaskId),
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => error.fmt(formatter),
            Self::UnknownProject(path) => write!(formatter, "{path} is not a Julka project"),
            Self::UnknownTask(TaskId(id)) => write!(formatter, "task {id} no longer exists"),
            Self::NeighboursOutOfOrder => {
                write!(formatter, "the task above must come before the task below")
            }
            Self::MisplacedNeighbour(TaskId(id)) => {
                write!(formatter, "task {id} is not in that column")
            }
        }
    }
}

impl std::error::Error for TaskError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::UnknownProject(_)
            | Self::UnknownTask(_)
            | Self::NeighboursOutOfOrder
            | Self::MisplacedNeighbour(_) => None,
        }
    }
}

impl From<rusqlite::Error> for TaskError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(StorageError::Database(error))
    }
}
