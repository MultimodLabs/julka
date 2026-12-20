use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{Connection, Row, ToSql, params};

use crate::projects::Project;
use crate::storage::Database;
use crate::tasks::{Position, Stage, Task, TaskError, TaskId, TaskRepository};

const TASKS_OF_PROJECT: &str = "SELECT tasks.id, title, objective, stage, position, archived
     FROM tasks JOIN projects ON projects.id = tasks.project_id
     WHERE projects.path = ?1 AND archived = ?2
     ORDER BY tasks.id";

pub struct SqliteTasks {
    database: Database,
}

impl SqliteTasks {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn tasks(&self, project: &str, archived: bool) -> Result<Vec<Task>, TaskError> {
        let connection = self.database.connection();
        let mut query = connection.prepare(TASKS_OF_PROJECT)?;
        let tasks = query.query_map(params![Project::at(project).path, archived], task)?;
        Ok(tasks.collect::<Result<_, _>>()?)
    }

    fn change(&self, id: TaskId, sql: &str, values: &[&dyn ToSql]) -> Result<(), TaskError> {
        let changed = self.database.connection().execute(sql, values)?;
        match changed {
            0 => Err(TaskError::UnknownTask(id)),
            _ => Ok(()),
        }
    }
}

impl TaskRepository for SqliteTasks {
    fn create(&self, project: &str, title: &str, objective: &str) -> Result<Task, TaskError> {
        let path = Project::at(project).path;
        let connection = self.database.connection();
        let last = last_to_do(&connection, &path)?;
        let position = Position::between(last.as_ref(), None).expect("a place after the last");
        let created = connection.execute(
            "INSERT INTO tasks (project_id, title, objective, stage, position)
             SELECT id, ?2, ?3, ?4, ?5 FROM projects WHERE path = ?1",
            params![path, title, objective, Stage::Todo, position],
        )?;
        match created {
            0 => Err(TaskError::UnknownProject(path)),
            _ => {
                let id = TaskId(connection.last_insert_rowid());
                Ok(Task::new(id, title, objective, position))
            }
        }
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

    fn move_to(&self, task: TaskId, stage: Stage, position: &Position) -> Result<(), TaskError> {
        self.change(
            task,
            "UPDATE tasks SET stage = ?2, position = ?3 WHERE id = ?1",
            params![task.0, stage, position],
        )
    }

    fn archive(&self, task: TaskId) -> Result<(), TaskError> {
        self.change(
            task,
            "UPDATE tasks SET archived = 1 WHERE id = ?1",
            params![task.0],
        )
    }

    fn unarchive(&self, task: TaskId) -> Result<(), TaskError> {
        self.change(
            task,
            "UPDATE tasks SET archived = 0 WHERE id = ?1",
            params![task.0],
        )
    }
}

fn last_to_do(connection: &Connection, project: &str) -> Result<Option<Position>, TaskError> {
    let mut query = connection.prepare(
        "SELECT position FROM tasks JOIN projects ON projects.id = tasks.project_id
         WHERE projects.path = ?1 AND stage = ?2",
    )?;
    let positions = query.query_map(params![project, Stage::Todo], |row| row.get(0))?;
    Ok(positions
        .collect::<Result<Vec<Position>, _>>()?
        .into_iter()
        .max())
}

fn task(row: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: TaskId(row.get(0)?),
        title: row.get(1)?,
        objective: row.get(2)?,
        stage: row.get(3)?,
        position: row.get(4)?,
        archived: row.get(5)?,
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
    fn a_moved_task_keeps_its_stage_and_place() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();
        let place = Position::between(Some(&task.position), None).unwrap();

        tasks.move_to(task.id, Stage::InReview, &place).unwrap();

        let moved = &tasks.list(SHOP).unwrap()[0];
        assert_eq!(moved.stage, Stage::InReview);
        assert_eq!(moved.position, place);
    }

    #[test]
    fn every_stage_is_kept() {
        let (_projects, tasks) = stores();
        let task = tasks.create(SHOP, "Fix", "").unwrap();

        for stage in [Stage::Todo, Stage::InProgress, Stage::InReview, Stage::Done] {
            tasks.move_to(task.id, stage, &task.position).unwrap();

            assert_eq!(tasks.list(SHOP).unwrap()[0].stage, stage);
        }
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
        tasks.move_to(task.id, Stage::Done, &task.position).unwrap();
        tasks.archive(task.id).unwrap();

        tasks.unarchive(task.id).unwrap();

        assert_eq!(tasks.list(SHOP).unwrap()[0].stage, Stage::Done);
        assert_eq!(tasks.list_archived(SHOP).unwrap(), vec![]);
    }

    #[test]
    fn changing_a_task_that_no_longer_exists_is_refused() {
        let (_projects, tasks) = stores();
        let gone = TaskId(42);
        let place = Position::between(None, None).unwrap();

        let refusals = [
            tasks.update(gone, "Fix", ""),
            tasks.move_to(gone, Stage::Done, &place),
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
    fn task_errors_explain_themselves() {
        let storage = TaskError::Storage(StorageError::Database(rusqlite::Error::InvalidQuery));
        let project = TaskError::UnknownProject("/code/unknown".into());
        let task = TaskError::UnknownTask(TaskId(42));

        assert!(
            storage
                .to_string()
                .starts_with("Julka's data is unavailable")
        );
        assert_eq!(project.to_string(), "/code/unknown is not a Julka project");
        assert_eq!(task.to_string(), "task 42 no longer exists");
        assert!(storage.source().is_some());
        assert!(project.source().is_none() && task.source().is_none());
    }
}
