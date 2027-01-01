use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::storage::StorageError;

pub(crate) const MIGRATION_STEPS: &[M<'static>] = &[
    M::up("CREATE TABLE projects (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE);"),
    M::up(
        "CREATE TABLE ticket_branches (
            project_id INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
            ticket INTEGER NOT NULL,
            branch TEXT NOT NULL,
            PRIMARY KEY (project_id, ticket, branch)
        );",
    ),
    M::up("ALTER TABLE ticket_branches ADD COLUMN title TEXT;"),
    M::up(
        "CREATE TABLE tasks (
            id INTEGER PRIMARY KEY,
            project_id INTEGER NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            objective TEXT NOT NULL,
            stage TEXT NOT NULL,
            position TEXT NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0
        );",
    ),
    M::up(
        "ALTER TABLE tasks ADD COLUMN ticket_number INTEGER;
         ALTER TABLE tasks ADD COLUMN ticket_url TEXT;
         CREATE UNIQUE INDEX one_task_per_ticket ON tasks (project_id, ticket_number);",
    ),
    M::up(
        "CREATE TABLE conversations (
            id INTEGER PRIMARY KEY,
            task_id INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            agent_conversation_id TEXT NOT NULL,
            working_dir TEXT NOT NULL,
            UNIQUE (task_id, agent_conversation_id)
        );",
    ),
];
const MIGRATIONS: Migrations<'static> = Migrations::from_slice(MIGRATION_STEPS);

#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(file: &Path) -> Result<Self, StorageError> {
        Self::prepare(Connection::open(file)?)
    }

    pub fn in_memory() -> Result<Self, StorageError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, StorageError> {
        MIGRATIONS.to_latest(&mut connection)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection.lock().expect("database lock")
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::testing::temp_file;

    fn version(database: &Database) -> usize {
        let version: u32 = database
            .connection()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        version as usize
    }

    #[test]
    fn a_new_database_has_every_migration() {
        let database = Database::in_memory().unwrap();

        assert_eq!(version(&database), MIGRATION_STEPS.len());
    }

    #[test]
    fn reopening_a_database_applies_no_migration_twice() {
        let (_folder, file) = temp_file();
        drop(Database::open(&file).unwrap());

        let reopened = Database::open(&file).unwrap();

        assert_eq!(version(&reopened), MIGRATION_STEPS.len());
    }

    #[test]
    fn a_database_of_a_previous_version_gets_the_missing_migrations() {
        let (_folder, file) = temp_file();
        let mut old = Connection::open(&file).unwrap();
        Migrations::from_slice(&MIGRATION_STEPS[..1])
            .to_latest(&mut old)
            .unwrap();
        old.execute("INSERT INTO projects (path) VALUES ('/code/stack')", [])
            .unwrap();
        drop(old);

        let upgraded = Database::open(&file).unwrap();

        assert_eq!(version(&upgraded), MIGRATION_STEPS.len());
        let kept: String = upgraded
            .connection()
            .query_row("SELECT path FROM projects", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept, "/code/stack");
    }

    #[test]
    fn copies_of_a_database_share_its_connection() {
        let database = Database::in_memory().unwrap();
        let copy = database.clone();

        database
            .connection()
            .execute("INSERT INTO projects (path) VALUES ('/code/stack')", [])
            .unwrap();

        let count: u32 = copy
            .connection()
            .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn a_database_written_by_a_newer_julka_is_refused() {
        let (_folder, file) = temp_file();
        Connection::open(&file)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();

        let error = Database::open(&file).err().unwrap();

        assert!(matches!(error, StorageError::Migration(_)));
        assert!(
            error
                .to_string()
                .starts_with("Julka's data cannot be upgraded")
        );
        assert!(error.source().is_some());
    }

    #[test]
    fn a_database_that_cannot_be_opened_is_an_error() {
        let error = Database::open(Path::new("/julka-missing-dir/julka.db"))
            .err()
            .unwrap();

        assert!(matches!(error, StorageError::Database(_)));
        assert!(error.to_string().starts_with("Julka's data is unavailable"));
        assert!(error.source().is_some());
    }
}
