use std::path::PathBuf;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};

use crate::forges::Ticket;
use crate::projects::Project;
use crate::storage::Database;
use crate::tasks::{
    Position, ProjectTask, Stage, Task, TaskError, TaskId, TaskRepository, TicketLink,
};

const SELECT_TASKS: &str = "SELECT tasks.id, title, objective, stage, position, archived,
     ticket_number, ticket_url";

pub struct SqliteTasks {
    database: Database,
}

impl SqliteTasks {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn tasks(&self, project: &str, archived: bool) -> Result<Vec<Task>, TaskError> {
        let connection = self.database.connection();
        let mut query = connection.prepare(&format!(
            "{SELECT_TASKS} FROM tasks JOIN projects ON projects.id = tasks.project_id
             WHERE projects.path = ?1 AND archived = ?2
             ORDER BY position, tasks.id"
        ))?;
        let tasks = query.query_map(params![Project::at(project).path, archived], task)?;
        Ok(tasks.collect::<Result<_, _>>()?)
    }

    fn change(&self, id: TaskId, sql: &str, values: &[&dyn ToSql]) -> Result<(), TaskError> {
        match self.database.connection().execute(sql, values)? {
            0 => Err(TaskError::UnknownTask(id)),
            _ => Ok(()),
        }
    }
}

impl TaskRepository for SqliteTasks {
    fn create(&self, project: &str, title: &str, objective: &str) -> Result<Task, TaskError> {
        let path = Project::at(project).path;
        let connection = self.database.connection();
        let project = project_at(&connection, &path)?;
        let position = below_the_last(&connection, project, Stage::Todo)?;
        let id = connection.query_row(
            "INSERT INTO tasks (project_id, title, objective, stage, position)
             VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
            params![project, title, objective, Stage::Todo, position],
            |row| row.get(0),
        )?;
        Ok(Task::new(TaskId(id), title, objective, position))
    }

    fn import(&self, project: &str, ticket: &Ticket) -> Result<Task, TaskError> {
        let path = Project::at(project).path;
        let connection = self.database.connection();
        let project = project_at(&connection, &path)?;
        let position = below_the_last(&connection, project, Stage::Todo)?;
        connection.execute(
            "INSERT INTO tasks
             (project_id, title, objective, stage, position, ticket_number, ticket_url)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (project_id, ticket_number) DO NOTHING",
            params![
                project,
                ticket.title,
                ticket.body,
                Stage::Todo,
                position,
                ticket.number,
                ticket.url
            ],
        )?;
        Ok(connection.query_row(
            &format!("{SELECT_TASKS} FROM tasks WHERE project_id = ?1 AND ticket_number = ?2"),
            params![project, ticket.number],
            task,
        )?)
    }

    fn find(&self, task: TaskId) -> Result<ProjectTask, TaskError> {
        let connection = self.database.connection();
        let (project, found) = found(
            connection.query_row(
                &format!(
                    "{SELECT_TASKS}, projects.path FROM tasks
                     JOIN projects ON projects.id = tasks.project_id WHERE tasks.id = ?1"
                ),
                [task.0],
                |row| Ok((row.get::<_, String>(8)?, self::task(row)?)),
            ),
            TaskError::UnknownTask(task),
        )?;
        Ok(ProjectTask {
            project: PathBuf::from(project),
            task: found,
        })
    }

    fn list(&self, project: &str) -> Result<Vec<Task>, TaskError> {
        self.tasks(project, false)
    }

    fn list_archived(&self, project: &str) -> Result<Vec<Task>, TaskError> {
        self.tasks(project, true)
    }

    fn update(&self, task: TaskId, title: &str, objective: &str) -> Result<(), TaskError> {
        self.change(
            task,
            "UPDATE tasks SET title = ?2, objective = ?3 WHERE id = ?1",
            params![task.0, title, objective],
        )
    }

    fn move_to(
        &self,
        task: TaskId,
        stage: Stage,
        above: Option<TaskId>,
        below: Option<TaskId>,
    ) -> Result<(), TaskError> {
        let connection = self.database.connection();
        let (project, _) = home_of(&connection, task)?;
        let column = Column {
            project,
            stage,
            moved: task,
        };
        let above = column.place_of(&connection, above)?;
        let below = column.place_of(&connection, below)?;
        let position = Position::between(above.as_ref(), below.as_ref())
            .ok_or(TaskError::NeighboursOutOfOrder)?;
        connection.execute(
            "UPDATE tasks SET stage = ?2, position = ?3 WHERE id = ?1",
            params![task.0, stage, position],
        )?;
        Ok(())
    }

    fn send_to(&self, task: TaskId, stage: Stage) -> Result<(), TaskError> {
        let connection = self.database.connection();
        let (project, _) = home_of(&connection, task)?;
        let position = below_the_last(&connection, project, stage)?;
        connection.execute(
            "UPDATE tasks SET stage = ?2, position = ?3 WHERE id = ?1",
            params![task.0, stage, position],
        )?;
        Ok(())
    }

    fn archive(&self, task: TaskId) -> Result<(), TaskError> {
        self.change(
            task,
            "UPDATE tasks SET archived = 1 WHERE id = ?1",
            params![task.0],
        )
    }

    fn unarchive(&self, task: TaskId) -> Result<(), TaskError> {
        let connection = self.database.connection();
        let (project, stage) = home_of(&connection, task)?;
        let position = below_the_last(&connection, project, stage)?;
        connection.execute(
            "UPDATE tasks SET archived = 0, position = ?2 WHERE id = ?1",
            params![task.0, position],
        )?;
        Ok(())
    }
}

struct Column {
    project: i64,
    stage: Stage,
    moved: TaskId,
}

impl Column {
    fn place_of(
        &self,
        connection: &Connection,
        neighbour: Option<TaskId>,
    ) -> Result<Option<Position>, TaskError> {
        let Some(neighbour) = neighbour else {
            return Ok(None);
        };
        found(
            connection.query_row(
                "SELECT position FROM tasks
                 WHERE id = ?1 AND id <> ?2 AND project_id = ?3 AND stage = ?4 AND archived = 0",
                params![neighbour.0, self.moved.0, self.project, self.stage],
                |row| row.get(0),
            ),
            TaskError::MisplacedNeighbour(neighbour),
        )
        .map(Some)
    }
}

pub(super) fn home_of(connection: &Connection, task: TaskId) -> Result<(i64, Stage), TaskError> {
    found(
        connection.query_row(
            "SELECT project_id, stage FROM tasks WHERE id = ?1",
            [task.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ),
        TaskError::UnknownTask(task),
    )
}

fn project_at(connection: &Connection, path: &str) -> Result<i64, TaskError> {
    found(
        connection.query_row("SELECT id FROM projects WHERE path = ?1", [path], |row| {
            row.get(0)
        }),
        TaskError::UnknownProject(path.to_string()),
    )
}

fn found<T>(row: rusqlite::Result<T>, missing: TaskError) -> Result<T, TaskError> {
    row.optional()?.ok_or(missing)
}

fn below_the_last(
    connection: &Connection,
    project: i64,
    stage: Stage,
) -> Result<Position, TaskError> {
    connection
        .query_row(
            "SELECT position FROM tasks WHERE project_id = ?1 AND stage = ?2
             ORDER BY position DESC LIMIT 1",
            params![project, stage],
            |row| row.get(0),
        )
        .optional()
        .map(|last: Option<Position>| {
            Position::between(last.as_ref(), None).expect("a place below the last")
        })
        .map_err(TaskError::from)
}

fn task(row: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: TaskId(row.get(0)?),
        title: row.get(1)?,
        objective: row.get(2)?,
        stage: row.get(3)?,
        position: row.get(4)?,
        archived: row.get(5)?,
        ticket: match (row.get(6)?, row.get(7)?) {
            (Some(number), Some(url)) => Some(TicketLink { number, url }),
            _ => None,
        },
    })
}

impl ToSql for Stage {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        let text = match self {
            Stage::Todo => "todo",
            Stage::InProgress => "in_progress",
            Stage::InReview => "in_review",
            Stage::Done => "done",
        };
        Ok(ToSqlOutput::from(text))
    }
}

impl FromSql for Stage {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "todo" => Ok(Stage::Todo),
            "in_progress" => Ok(Stage::InProgress),
            "in_review" => Ok(Stage::InReview),
            "done" => Ok(Stage::Done),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

impl ToSql for Position {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.to_text()))
    }
}

impl FromSql for Position {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Position::from_text(value.as_str()?).ok_or(FromSqlError::InvalidType)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::forges::Ticket;
    use crate::projects::{ProjectRepository, SqliteProjects};
    use crate::storage::StorageError;
    use crate::testing::temp_file;

    const SHOP: &str = "/code/shop";

    fn stores() -> (SqliteProjects, SqliteTasks) {
        let database = Database::in_memory().unwrap();
        let projects = SqliteProjects::new(database.clone());
        projects.add(SHOP).unwrap();
        (projects, SqliteTasks::new(database))
    }

    fn ticket(number: u32, body: &str) -> Ticket {
        Ticket {
            number,
            title: format!("Issue {number}"),
            body: body.to_string(),
            author: "GSadee".into(),
            opened_at: "2026-12-10T08:00:00Z".into(),
            url: format!("https://github.com/Sylius/Sylius/issues/{number}"),
        }
    }

    fn titles(tasks: Vec<Task>) -> Vec<String> {
        tasks.into_iter().map(|task| task.title).collect()
    }

    #[test]
    fn a_created_task_is_listed_to_do() {
        let (_projects, tasks) = stores();

        let created = tasks
            .create(SHOP, "Fix the cart", "Totals are wrong")
            .unwrap();

        assert_eq!(created.stage, Stage::Todo);
        assert_eq!(tasks.list(SHOP).unwrap(), vec![created]);
    }

    #[test]
    fn a_new_task_goes_to_the_bottom_of_to_do() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();

        let second = tasks.create(SHOP, "Second", "").unwrap();

        assert!(first.position < second.position);
    }

    #[test]
    fn a_new_task_goes_below_the_archived_ones_too() {
        let (_projects, tasks) = stores();
        let archived = tasks.create(SHOP, "Archived", "").unwrap();
        tasks.archive(archived.id).unwrap();

        let created = tasks.create(SHOP, "Second", "").unwrap();

        assert!(archived.position < created.position);
    }

    #[test]
    fn a_created_task_comes_from_no_ticket() {
        let (_projects, tasks) = stores();

        let created = tasks.create(SHOP, "Fix the cart", "").unwrap();

        assert_eq!(created.ticket, None);
    }

    #[test]
    fn an_imported_ticket_becomes_a_task_to_do() {
        let (_projects, tasks) = stores();

        let imported = tasks.import(SHOP, &ticket(12, "Totals are wrong")).unwrap();

        assert_eq!(imported.title, "Issue 12");
        assert_eq!(imported.objective, "Totals are wrong");
        assert_eq!(imported.stage, Stage::Todo);
        assert_eq!(
            imported.ticket,
            Some(TicketLink {
                number: 12,
                url: "https://github.com/Sylius/Sylius/issues/12".into(),
            })
        );
        assert_eq!(tasks.list(SHOP).unwrap(), vec![imported]);
    }

    #[test]
    fn an_imported_ticket_goes_to_the_bottom_of_to_do() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();

        let imported = tasks.import(SHOP, &ticket(12, "")).unwrap();

        assert!(first.position < imported.position);
    }

    #[test]
    fn a_ticket_with_an_empty_body_gives_a_task_without_objective() {
        let (_projects, tasks) = stores();

        let imported = tasks.import(SHOP, &ticket(12, "")).unwrap();

        assert_eq!(imported.objective, "");
    }

    #[test]
    fn importing_a_ticket_again_gives_its_task_back() {
        let (_projects, tasks) = stores();
        let first = tasks.import(SHOP, &ticket(12, "")).unwrap();
        tasks
            .move_to(first.id, Stage::InReview, None, None)
            .unwrap();

        let again = tasks.import(SHOP, &ticket(12, "Edited since")).unwrap();

        assert_eq!(again.id, first.id);
        assert_eq!(again.stage, Stage::InReview);
        assert_eq!(again.objective, "");
        assert_eq!(tasks.list(SHOP).unwrap(), vec![again]);
    }

    #[test]
    fn importing_an_archived_ticket_again_gives_the_archived_task() {
        let (_projects, tasks) = stores();
        let first = tasks.import(SHOP, &ticket(12, "")).unwrap();
        tasks.archive(first.id).unwrap();

        let again = tasks.import(SHOP, &ticket(12, "")).unwrap();

        assert_eq!(again.id, first.id);
        assert!(again.archived);
        assert!(tasks.list(SHOP).unwrap().is_empty());
    }

    #[test]
    fn the_same_ticket_number_in_two_projects_gives_two_tasks() {
        let (projects, tasks) = stores();
        projects.add("/code/blog").unwrap();
        let shop = tasks.import(SHOP, &ticket(12, "")).unwrap();

        let blog = tasks.import("/code/blog", &ticket(12, "")).unwrap();

        assert_ne!(shop.id, blog.id);
    }

    #[test]
    fn a_ticket_of_an_unknown_project_is_refused() {
        let (_projects, tasks) = stores();

        let refused = tasks
            .import("/code/unknown", &ticket(12, ""))
            .err()
            .unwrap();

        assert!(matches!(refused, TaskError::UnknownProject(path) if path == "/code/unknown"));
    }

    #[test]
    fn a_task_of_an_unknown_project_is_refused() {
        let (_projects, tasks) = stores();

        let refused = tasks.create("/code/unknown", "Fix", "").err().unwrap();

        assert!(matches!(refused, TaskError::UnknownProject(path) if path == "/code/unknown"));
    }

    #[test]
    fn a_project_lists_only_its_own_tasks() {
        let (projects, tasks) = stores();
        projects.add("/code/blog").unwrap();
        tasks.create(SHOP, "Shop task", "").unwrap();
        tasks.create("/code/blog", "Blog task", "").unwrap();

        assert_eq!(titles(tasks.list(SHOP).unwrap()), vec!["Shop task"]);
    }

    #[test]
    fn a_project_path_is_matched_however_it_ends() {
        let (_projects, tasks) = stores();
        tasks.create("/code/shop/", "Fix", "").unwrap();

        assert_eq!(titles(tasks.list(SHOP).unwrap()), vec!["Fix"]);
    }

    #[test]
    fn an_updated_task_keeps_its_new_title_and_objective() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        tasks
            .update(task.id, "Fix the cart", "Totals are wrong")
            .unwrap();

        let updated = &tasks.list(SHOP).unwrap()[0];
        assert_eq!(updated.title, "Fix the cart");
        assert_eq!(updated.objective, "Totals are wrong");
    }

    #[test]
    fn a_moved_task_keeps_its_stage() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        tasks.move_to(task.id, Stage::InReview, None, None).unwrap();

        assert_eq!(tasks.list(SHOP).unwrap()[0].stage, Stage::InReview);
    }

    #[test]
    fn every_stage_is_kept() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        for stage in [Stage::Todo, Stage::InProgress, Stage::InReview, Stage::Done] {
            tasks.move_to(task.id, stage, None, None).unwrap();

            assert_eq!(tasks.list(SHOP).unwrap()[0].stage, stage);
        }
    }

    #[test]
    fn tasks_are_listed_in_their_order() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();
        let third = tasks.create(SHOP, "Third", "").unwrap();

        tasks
            .move_to(third.id, Stage::Todo, Some(first.id), Some(second.id))
            .unwrap();

        assert_eq!(
            titles(tasks.list(SHOP).unwrap()),
            vec!["First", "Third", "Second"]
        );
    }

    #[test]
    fn a_task_moved_below_the_last_one_goes_to_the_bottom() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();

        tasks
            .move_to(first.id, Stage::Todo, Some(second.id), None)
            .unwrap();

        assert_eq!(titles(tasks.list(SHOP).unwrap()), vec!["Second", "First"]);
    }

    #[test]
    fn a_task_moved_above_the_first_one_goes_to_the_top() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();

        tasks
            .move_to(second.id, Stage::Todo, None, Some(first.id))
            .unwrap();

        assert_eq!(titles(tasks.list(SHOP).unwrap()), vec!["Second", "First"]);
    }

    #[test]
    fn neighbours_given_in_the_wrong_order_are_refused() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();
        let third = tasks.create(SHOP, "Third", "").unwrap();

        let refused = tasks.move_to(third.id, Stage::Todo, Some(second.id), Some(first.id));

        assert!(matches!(refused, Err(TaskError::NeighboursOutOfOrder)));
    }

    #[test]
    fn a_neighbour_that_no_longer_exists_is_refused() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        let refused = tasks.move_to(task.id, Stage::Todo, Some(TaskId(42)), None);

        assert!(matches!(
            refused,
            Err(TaskError::MisplacedNeighbour(TaskId(42)))
        ));
    }

    #[test]
    fn a_neighbour_of_another_column_is_refused() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();

        let refused = tasks.move_to(second.id, Stage::Done, Some(first.id), None);

        assert!(matches!(refused, Err(TaskError::MisplacedNeighbour(id)) if id == first.id));
    }

    #[test]
    fn a_neighbour_of_another_project_is_refused() {
        let (projects, tasks) = stores();
        projects.add("/code/blog").unwrap();
        let blog = tasks.create("/code/blog", "Blog task", "").unwrap();
        let shop = tasks.create(SHOP, "Shop task", "").unwrap();

        let refused = tasks.move_to(shop.id, Stage::Todo, Some(blog.id), None);

        assert!(matches!(refused, Err(TaskError::MisplacedNeighbour(id)) if id == blog.id));
    }

    #[test]
    fn an_archived_neighbour_is_refused() {
        let (_projects, tasks) = stores();
        let archived = tasks.create(SHOP, "Archived", "").unwrap();
        let task = tasks.create(SHOP, "Fix", "").unwrap();
        tasks.archive(archived.id).unwrap();

        let refused = tasks.move_to(task.id, Stage::Todo, Some(archived.id), None);

        assert!(matches!(refused, Err(TaskError::MisplacedNeighbour(id)) if id == archived.id));
    }

    #[test]
    fn a_task_is_not_its_own_neighbour() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        let refused = tasks.move_to(task.id, Stage::Todo, Some(task.id), None);

        assert!(matches!(refused, Err(TaskError::MisplacedNeighbour(id)) if id == task.id));
    }

    #[test]
    fn a_found_task_tells_its_project() {
        let (_projects, tasks) = stores();
        let created = tasks.create(SHOP, "Fix the cart", "Totals").unwrap();

        let found = tasks.find(created.id).unwrap();

        assert_eq!(
            found,
            ProjectTask {
                project: PathBuf::from(SHOP),
                task: created
            }
        );
    }

    #[test]
    fn an_unknown_task_is_not_found() {
        let (_projects, tasks) = stores();

        let missing = tasks.find(TaskId(9));

        assert!(matches!(missing, Err(TaskError::UnknownTask(TaskId(9)))));
    }

    #[test]
    fn a_task_sent_to_a_stage_goes_to_the_bottom_of_it() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();
        tasks
            .move_to(second.id, Stage::InProgress, None, None)
            .unwrap();

        tasks.send_to(first.id, Stage::InProgress).unwrap();

        let listed = tasks.list(SHOP).unwrap();
        assert_eq!(titles(listed.clone()), vec!["Second", "First"]);
        assert_eq!(listed[1].stage, Stage::InProgress);
    }

    #[test]
    fn an_unknown_task_cannot_be_sent_anywhere() {
        let (_projects, tasks) = stores();

        let refused = tasks.send_to(TaskId(9), Stage::InProgress);

        assert!(matches!(refused, Err(TaskError::UnknownTask(TaskId(9)))));
    }

    #[test]
    fn an_archived_task_is_listed_only_in_the_archive() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        tasks.archive(task.id).unwrap();

        assert_eq!(tasks.list(SHOP).unwrap(), vec![]);
        assert_eq!(tasks.list_archived(SHOP).unwrap(), vec![task.archive()]);
    }

    #[test]
    fn an_unarchived_task_is_back_at_its_stage() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();
        tasks.move_to(task.id, Stage::Done, None, None).unwrap();
        tasks.archive(task.id).unwrap();

        tasks.unarchive(task.id).unwrap();

        assert_eq!(tasks.list(SHOP).unwrap()[0].stage, Stage::Done);
        assert_eq!(tasks.list_archived(SHOP).unwrap(), vec![]);
    }

    #[test]
    fn an_unarchived_task_goes_to_the_bottom_of_its_column() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        tasks.create(SHOP, "Second", "").unwrap();
        tasks.archive(first.id).unwrap();

        tasks.unarchive(first.id).unwrap();

        assert_eq!(titles(tasks.list(SHOP).unwrap()), vec!["Second", "First"]);
    }

    #[test]
    fn a_task_fits_between_two_once_one_of_them_is_unarchived() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();
        let third = tasks.create(SHOP, "Third", "").unwrap();
        tasks.move_to(first.id, Stage::Done, None, None).unwrap();
        tasks.archive(first.id).unwrap();
        tasks.move_to(second.id, Stage::Done, None, None).unwrap();
        tasks.unarchive(first.id).unwrap();

        tasks
            .move_to(third.id, Stage::Done, Some(second.id), Some(first.id))
            .unwrap();

        assert_eq!(
            titles(tasks.list(SHOP).unwrap()),
            vec!["Second", "Third", "First"]
        );
    }

    #[test]
    fn changing_a_task_that_no_longer_exists_is_refused() {
        let (_projects, tasks) = stores();
        let gone = TaskId(42);

        let refusals = [
            tasks.update(gone, "Fix", ""),
            tasks.move_to(gone, Stage::Done, None, None),
            tasks.archive(gone),
            tasks.unarchive(gone),
        ];

        for refused in refusals {
            assert!(matches!(refused, Err(TaskError::UnknownTask(TaskId(42)))));
        }
    }

    #[test]
    fn a_removed_project_takes_its_tasks_with_it() {
        let (projects, tasks) = stores();
        tasks.create(SHOP, "Fix", "").unwrap();

        projects.remove(SHOP).unwrap();
        projects.add(SHOP).unwrap();

        assert_eq!(tasks.list(SHOP).unwrap(), vec![]);
        assert_eq!(tasks.list_archived(SHOP).unwrap(), vec![]);
    }

    #[test]
    fn tasks_are_kept_between_runs() {
        let (_folder, file) = temp_file();
        let database = Database::open(&file).unwrap();
        SqliteProjects::new(database.clone()).add(SHOP).unwrap();
        let created = SqliteTasks::new(database)
            .create(SHOP, "Fix", "Totals")
            .unwrap();

        let reopened = SqliteTasks::new(Database::open(&file).unwrap());

        assert_eq!(reopened.list(SHOP).unwrap(), vec![created]);
    }

    #[test]
    fn a_task_stored_with_an_unknown_stage_is_an_error() {
        let (_projects, tasks) = stores();
        tasks.create(SHOP, "Fix", "").unwrap();
        tasks
            .database
            .connection()
            .execute("UPDATE tasks SET stage = 'blocked'", [])
            .unwrap();

        assert!(matches!(tasks.list(SHOP), Err(TaskError::Storage(_))));
    }

    #[test]
    fn a_task_stored_with_an_unreadable_place_is_an_error() {
        let (_projects, tasks) = stores();
        tasks.create(SHOP, "Fix", "").unwrap();
        tasks
            .database
            .connection()
            .execute("UPDATE tasks SET position = 'not hex'", [])
            .unwrap();

        assert!(matches!(tasks.list(SHOP), Err(TaskError::Storage(_))));
        assert!(matches!(
            tasks.create(SHOP, "Second", ""),
            Err(TaskError::Storage(_))
        ));
    }

    #[test]
    fn a_neighbour_stored_with_an_unreadable_place_is_an_error() {
        let (_projects, tasks) = stores();
        let first = tasks.create(SHOP, "First", "").unwrap();
        let second = tasks.create(SHOP, "Second", "").unwrap();
        tasks
            .database
            .connection()
            .execute(
                "UPDATE tasks SET position = 'not hex' WHERE id = ?1",
                [first.id.0],
            )
            .unwrap();

        let refused = tasks.move_to(second.id, Stage::Todo, Some(first.id), None);

        assert!(matches!(refused, Err(TaskError::Storage(_))));
    }

    #[test]
    fn a_task_id_too_large_for_the_ui_is_an_error() {
        let (_projects, tasks) = stores();
        tasks.create(SHOP, "First", "").unwrap();
        tasks
            .database
            .connection()
            .execute("UPDATE tasks SET id = 5000000000", [])
            .unwrap();

        let refused = tasks.create(SHOP, "Second", "");

        assert!(matches!(refused, Err(TaskError::Storage(_))));
    }

    #[test]
    fn task_errors_explain_themselves() {
        let storage = TaskError::Storage(StorageError::Database(rusqlite::Error::InvalidQuery));
        let project = TaskError::UnknownProject("/code/unknown".into());
        let task = TaskError::UnknownTask(TaskId(42));
        let order = TaskError::NeighboursOutOfOrder;
        let neighbour = TaskError::MisplacedNeighbour(TaskId(7));

        assert!(
            storage
                .to_string()
                .starts_with("Julka's data is unavailable")
        );
        assert_eq!(project.to_string(), "/code/unknown is not a Julka project");
        assert_eq!(task.to_string(), "task 42 no longer exists");
        assert_eq!(
            order.to_string(),
            "the task above must come before the task below"
        );
        assert!(storage.source().is_some());
        assert!(project.source().is_none() && task.source().is_none());
        assert_eq!(neighbour.to_string(), "task 7 is not in that column");
        assert!(order.source().is_none() && neighbour.source().is_none());
    }
}
