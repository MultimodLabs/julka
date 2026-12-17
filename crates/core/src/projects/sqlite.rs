use rusqlite::{Row, params};

use crate::projects::{Project, ProjectRepository, TicketBranch, TicketLinks};
use crate::storage::{Database, StorageError};

const LATEST_TICKET_BRANCHES: &str = "SELECT link.ticket, link.branch, link.title
     FROM ticket_branches AS link
     JOIN projects ON projects.id = link.project_id
     WHERE projects.path = ?1
       AND link.rowid = (
           SELECT MAX(rowid) FROM ticket_branches
           WHERE project_id = link.project_id AND ticket = link.ticket
       )
     ORDER BY link.ticket";

pub struct SqliteProjects {
    database: Database,
}

impl SqliteProjects {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl ProjectRepository for SqliteProjects {
    fn list(&self) -> Result<Vec<Project>, StorageError> {
        let connection = self.database.connection();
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
        self.database.connection().execute(
            "INSERT OR IGNORE INTO projects (path) VALUES (?1)",
            params![project.path],
        )?;
        Ok(project)
    }

    fn remove(&self, path: &str) -> Result<(), StorageError> {
        self.database.connection().execute(
            "DELETE FROM projects WHERE path = ?1",
            params![Project::at(path).path],
        )?;
        Ok(())
    }
}

impl TicketLinks for SqliteProjects {
    fn link_ticket(
        &self,
        project: &str,
        ticket: u32,
        branch: &str,
        title: &str,
    ) -> Result<(), StorageError> {
        self.database.connection().execute(
            "INSERT OR REPLACE INTO ticket_branches (project_id, ticket, branch, title)
             SELECT id, ?2, ?3, ?4 FROM projects WHERE path = ?1",
            params![Project::at(project).path, ticket, branch, title],
        )?;
        Ok(())
    }

    fn ticket_branches(&self, project: &str) -> Result<Vec<TicketBranch>, StorageError> {
        let connection = self.database.connection();
        let mut query = connection.prepare(LATEST_TICKET_BRANCHES)?;
        let links = query.query_map(params![Project::at(project).path], ticket_branch)?;
        Ok(links.collect::<Result<_, _>>()?)
    }
}

fn ticket_branch(row: &Row) -> rusqlite::Result<TicketBranch> {
    Ok(TicketBranch {
        ticket: row.get(0)?,
        branch: row.get(1)?,
        title: row.get(2)?,
    })
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use rusqlite_migration::Migrations;

    use super::*;
    use crate::storage::MIGRATION_STEPS;
    use crate::testing::temp_file;

    fn store() -> SqliteProjects {
        SqliteProjects::new(Database::in_memory().unwrap())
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
        let (_folder, file) = temp_file();
        SqliteProjects::new(Database::open(&file).unwrap())
            .add("/code/julka")
            .unwrap();

        let reopened = SqliteProjects::new(Database::open(&file).unwrap());

        assert_eq!(paths(&reopened), vec!["/code/julka"]);
    }

    fn linked(ticket: u32, branch: &str) -> TicketBranch {
        TicketBranch {
            ticket,
            branch: branch.to_string(),
            title: Some("Cart".into()),
        }
    }

    #[test]
    fn a_project_starts_with_no_ticket_branches() {
        let store = store();
        store.add("/code/stack").unwrap();

        assert_eq!(store.ticket_branches("/code/stack").unwrap(), vec![]);
    }

    #[test]
    fn a_linked_ticket_gives_its_branch() {
        let store = store();
        store.add("/code/stack").unwrap();

        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();

        assert_eq!(
            store.ticket_branches("/code/stack").unwrap(),
            vec![linked(450, "fix/#450-cache")]
        );
    }

    #[test]
    fn the_latest_branch_of_a_ticket_wins() {
        let store = store();
        store.add("/code/stack").unwrap();

        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();
        store
            .link_ticket("/code/stack", 450, "fix/#450-other", "Cart")
            .unwrap();
        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();

        assert_eq!(
            store.ticket_branches("/code/stack").unwrap(),
            vec![linked(450, "fix/#450-cache")]
        );
    }

    #[test]
    fn every_ticket_keeps_its_own_branch() {
        let store = store();
        store.add("/code/stack").unwrap();

        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();
        store
            .link_ticket("/code/stack", 12, "fix/#12-typo", "Cart")
            .unwrap();

        assert_eq!(
            store.ticket_branches("/code/stack").unwrap(),
            vec![linked(12, "fix/#12-typo"), linked(450, "fix/#450-cache")]
        );
    }

    #[test]
    fn ticket_branches_belong_to_their_project() {
        let store = store();
        store.add("/code/stack").unwrap();
        store.add("/code/sylius").unwrap();

        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();

        assert_eq!(store.ticket_branches("/code/sylius").unwrap(), vec![]);
    }

    #[test]
    fn a_ticket_branch_is_found_whatever_the_trailing_separator() {
        let store = store();
        store.add("/code/stack").unwrap();

        store
            .link_ticket("/code/stack/", 450, "fix/#450-cache", "Cart")
            .unwrap();

        assert_eq!(
            store.ticket_branches("/code/stack").unwrap(),
            vec![linked(450, "fix/#450-cache")]
        );
    }

    #[test]
    fn a_removed_project_forgets_its_ticket_branches() {
        let store = store();
        store.add("/code/stack").unwrap();
        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();

        store.remove("/code/stack").unwrap();
        store.add("/code/stack").unwrap();

        assert_eq!(store.ticket_branches("/code/stack").unwrap(), vec![]);
    }

    #[test]
    fn a_ticket_of_an_unknown_project_is_not_linked() {
        let store = store();

        store
            .link_ticket("/code/unknown", 450, "fix/#450-cache", "Cart")
            .unwrap();
        store.add("/code/unknown").unwrap();

        assert_eq!(store.ticket_branches("/code/unknown").unwrap(), vec![]);
    }

    #[test]
    fn ticket_branches_are_kept_between_runs() {
        let (_folder, file) = temp_file();
        let store = SqliteProjects::new(Database::open(&file).unwrap());
        store.add("/code/stack").unwrap();
        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cart")
            .unwrap();
        drop(store);

        let reopened = SqliteProjects::new(Database::open(&file).unwrap());

        assert_eq!(
            reopened.ticket_branches("/code/stack").unwrap(),
            vec![linked(450, "fix/#450-cache")]
        );
    }

    #[test]
    fn a_linked_ticket_keeps_the_title_of_its_latest_start() {
        let store = store();
        store.add("/code/stack").unwrap();

        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cache")
            .unwrap();
        store
            .link_ticket("/code/stack", 450, "fix/#450-cache", "Cacheable hooks")
            .unwrap();

        assert_eq!(
            store.ticket_branches("/code/stack").unwrap()[0].title,
            Some("Cacheable hooks".into())
        );
    }

    #[test]
    fn a_ticket_linked_before_titles_were_kept_has_no_title() {
        let (_folder, file) = temp_file();
        let mut old = Connection::open(&file).unwrap();
        Migrations::from_slice(&MIGRATION_STEPS[..2])
            .to_latest(&mut old)
            .unwrap();
        old.execute_batch(
            "INSERT INTO projects (path) VALUES ('/code/stack');
             INSERT INTO ticket_branches VALUES (1, 450, 'fix/#450-cache');",
        )
        .unwrap();
        drop(old);

        let reopened = SqliteProjects::new(Database::open(&file).unwrap());

        assert_eq!(
            reopened.ticket_branches("/code/stack").unwrap(),
            vec![TicketBranch {
                ticket: 450,
                branch: "fix/#450-cache".into(),
                title: None,
            }]
        );
    }
}
