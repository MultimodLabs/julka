use std::fmt;

use crate::projects::Project;

pub trait ProjectRepository {
    fn list(&self) -> Result<Vec<Project>, StorageError>;
    fn add(&self, path: &str) -> Result<Project, StorageError>;
    fn remove(&self, path: &str) -> Result<(), StorageError>;
}

#[derive(Debug)]
pub enum StorageError {
    Database(rusqlite::Error),
    Migration(rusqlite_migration::Error),
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "the project list is unavailable: {error}"),
            Self::Migration(error) => {
                write!(formatter, "the project list cannot be upgraded: {error}")
            }
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::Migration(error) => Some(error),
        }
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<rusqlite_migration::Error> for StorageError {
    fn from(error: rusqlite_migration::Error) -> Self {
        Self::Migration(error)
    }
}
