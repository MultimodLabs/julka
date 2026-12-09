use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};

use crate::projects::{Project, ProjectRepository, StorageError};

const MIGRATION_STEPS: &[M<'static>] = &[M::up(
    "CREATE TABLE projects (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE);",
)];
const MIGRATIONS: Migrations<'static> = Migrations::from_slice(MIGRATION_STEPS);

pub struct SqliteProjects {
    connection: Mutex<Connection>,
}

impl SqliteProjects {
    pub fn open(file: &Path) -> Result<Self, StorageError> {
        Self::prepare(Connection::open(file)?)
    }

    pub fn in_memory() -> Result<Self, StorageError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, StorageError> {
        MIGRATIONS.to_latest(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connection.lock().expect("project store lock")
    }
}

impl ProjectRepository for SqliteProjects {
    fn list(&self) -> Result<Vec<Project>, StorageError> {
        let connection = self.connection();
        let mut query = connection.prepare("SELECT path FROM projects ORDER BY id")?;
        let paths = query.query_map([], |row| row.get::<_, String>(0))?;
        Ok(paths
            .collect::<Result<Vec<_>, _>>()?
            .iter()
            .map(|path| Project::at(path))
            .collect())
    }

    fn add(&self, path: &str) -> Result<Project, StorageError> {
        let project = Project::at(path);
        self.connection().execute(
            "INSERT OR IGNORE INTO projects (path) VALUES (?1)",
            params![project.path],
        )?;
        Ok(project)
    }

    fn remove(&self, path: &str) -> Result<(), StorageError> {
        self.connection().execute(
            "DELETE FROM projects WHERE path = ?1",
            params![Project::at(path).path],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn store() -> SqliteProjects {
        SqliteProjects::in_memory().unwrap()
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("julka-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("julka.db")
    }

    fn paths(store: &SqliteProjects) -> Vec<String> {
        store
            .list()
            .unwrap()
            .into_iter()
            .map(|project| project.path)
            .collect()
    }

    #[test]
    fn a_new_store_has_no_projects() {
        assert_eq!(store().list().unwrap(), vec![]);
    }

    #[test]
    fn an_added_project_is_listed() {
        let store = store();

        let added = store.add("/code/julka").unwrap();

        assert_eq!(added, Project::at("/code/julka"));
        assert_eq!(store.list().unwrap(), vec![added]);
    }

    #[test]
    fn projects_are_listed_in_the_order_they_were_added() {
        let store = store();

        store.add("/code/sylius").unwrap();
        store.add("/code/julka").unwrap();

        assert_eq!(paths(&store), vec!["/code/sylius", "/code/julka"]);
    }

    #[test]
    fn a_folder_is_added_only_once() {
        let store = store();

        store.add("/code/julka").unwrap();
        store.add("/code/julka").unwrap();

        assert_eq!(paths(&store), vec!["/code/julka"]);
    }

    #[test]
    fn a_folder_written_with_a_trailing_separator_is_the_same_project() {
        let store = store();

        store.add("/code/julka").unwrap();
        store.add("/code/julka/").unwrap();
        store.remove("/code/julka/").unwrap();

        assert_eq!(paths(&store), Vec::<String>::new());
    }

    #[test]
    fn a_removed_project_is_no_longer_listed() {
        let store = store();
        store.add("/code/julka").unwrap();
        store.add("/code/sylius").unwrap();

        store.remove("/code/julka").unwrap();

        assert_eq!(paths(&store), vec!["/code/sylius"]);
    }

    #[test]
    fn removing_an_unknown_project_is_harmless() {
        assert!(store().remove("/code/unknown").is_ok());
    }

    #[test]
    fn projects_are_kept_between_runs() {
        let file = temp_file("kept");
        SqliteProjects::open(&file)
            .unwrap()
            .add("/code/julka")
            .unwrap();

        let reopened = SqliteProjects::open(&file).unwrap();

        assert_eq!(paths(&reopened), vec!["/code/julka"]);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_store_written_by_a_newer_julka_is_refused() {
        let file = temp_file("newer");
        Connection::open(&file)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();

        let error = SqliteProjects::open(&file).err().unwrap();

        assert!(matches!(error, StorageError::Migration(_)));
        assert!(
            error
                .to_string()
                .starts_with("the project list cannot be upgraded")
        );
        assert!(error.source().is_some());
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_store_that_cannot_be_opened_is_an_error() {
        let error = SqliteProjects::open(Path::new("/julka-missing-dir/julka.db"))
            .err()
            .unwrap();

        assert!(matches!(error, StorageError::Database(_)));
        assert!(
            error
                .to_string()
                .starts_with("the project list is unavailable")
        );
        assert!(error.source().is_some());
    }
}
