use crate::projects::Project;
use crate::storage::StorageError;

pub trait ProjectRepository {
    fn list(&self) -> Result<Vec<Project>, StorageError>;
    fn add(&self, path: &str) -> Result<Project, StorageError>;
    fn remove(&self, path: &str) -> Result<(), StorageError>;
}
