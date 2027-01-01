use std::path::{Path, PathBuf};

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{Row, ToSql, params};

use crate::agent::{ConversationKind, ConversationLog, Owner, RecordError};
use crate::storage::Database;
use crate::tasks::sqlite::home_of;
use crate::tasks::{Conversation, ConversationRepository, TaskError, TaskId};

pub struct SqliteConversations {
    database: Database,
}

impl SqliteConversations {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl SqliteConversations {
    fn insert(
        &self,
        owner: Owner,
        agent_conversation_id: &str,
        working_dir: &Path,
    ) -> Result<(), TaskError> {
        let connection = self.database.connection();
        home_of(&connection, owner.task)?;
        connection.execute(
            "INSERT INTO conversations (task_id, kind, agent_conversation_id, working_dir)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (task_id, agent_conversation_id) DO NOTHING",
            params![
                owner.task.0,
                owner.kind,
                agent_conversation_id,
                working_dir.to_string_lossy()
            ],
        )?;
        Ok(())
    }
}

impl ConversationLog for SqliteConversations {
    fn record(
        &self,
        owner: Owner,
        agent_conversation_id: &str,
        working_dir: &Path,
    ) -> Result<(), RecordError> {
        Ok(self.insert(owner, agent_conversation_id, working_dir)?)
    }
}

impl ConversationRepository for SqliteConversations {
    fn of_task(&self, task: TaskId) -> Result<Vec<Conversation>, TaskError> {
        let connection = self.database.connection();
        let mut query = connection.prepare(
            "SELECT task_id, kind, agent_conversation_id, working_dir
             FROM conversations WHERE task_id = ?1 ORDER BY id",
        )?;
        let conversations = query.query_map([task.0], conversation)?;
        Ok(conversations.collect::<Result<_, _>>()?)
    }
}

fn conversation(row: &Row) -> rusqlite::Result<Conversation> {
    Ok(Conversation {
        task: TaskId(row.get(0)?),
        kind: row.get(1)?,
        agent_conversation_id: row.get(2)?,
        working_dir: PathBuf::from(row.get::<_, String>(3)?),
    })
}

impl ToSql for ConversationKind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match self {
            ConversationKind::Build => Ok(ToSqlOutput::from("build")),
        }
    }
}

impl FromSql for ConversationKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "build" => Ok(ConversationKind::Build),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{ProjectRepository, SqliteProjects};
    use crate::tasks::{SqliteTasks, TaskRepository};

    const SHOP: &str = "/code/shop";

    struct Stores {
        projects: SqliteProjects,
        tasks: SqliteTasks,
        conversations: SqliteConversations,
    }

    fn stores() -> Stores {
        let database = Database::in_memory().unwrap();
        let projects = SqliteProjects::new(database.clone());
        projects.add(SHOP).unwrap();
        Stores {
            projects,
            tasks: SqliteTasks::new(database.clone()),
            conversations: SqliteConversations::new(database),
        }
    }

    fn build_of(task: TaskId) -> Owner {
        Owner {
            task,
            kind: ConversationKind::Build,
        }
    }

    fn build(task: TaskId, id: &str) -> Conversation {
        Conversation {
            task,
            kind: ConversationKind::Build,
            agent_conversation_id: id.into(),
            working_dir: PathBuf::from("/code/shop"),
        }
    }

    #[test]
    fn a_recorded_conversation_is_listed_with_its_task() {
        let stores = stores();
        let task = stores.tasks.create(SHOP, "Fix", "").unwrap().id;

        stores
            .conversations
            .record(build_of(task), "s1", Path::new(SHOP))
            .unwrap();

        assert_eq!(
            stores.conversations.of_task(task).unwrap(),
            vec![build(task, "s1")]
        );
    }

    #[test]
    fn a_task_lists_its_conversations_in_the_order_they_started() {
        let stores = stores();
        let task = stores.tasks.create(SHOP, "Fix", "").unwrap().id;

        for id in ["s2", "s1"] {
            stores
                .conversations
                .record(build_of(task), id, Path::new(SHOP))
                .unwrap();
        }

        assert_eq!(
            stores.conversations.of_task(task).unwrap(),
            vec![build(task, "s2"), build(task, "s1")]
        );
    }

    #[test]
    fn recording_a_resumed_conversation_again_keeps_one() {
        let stores = stores();
        let task = stores.tasks.create(SHOP, "Fix", "").unwrap().id;

        for _ in 0..2 {
            stores
                .conversations
                .record(build_of(task), "s1", Path::new(SHOP))
                .unwrap();
        }

        assert_eq!(stores.conversations.of_task(task).unwrap().len(), 1);
    }

    #[test]
    fn a_task_lists_only_its_own_conversations() {
        let stores = stores();
        let first = stores.tasks.create(SHOP, "First", "").unwrap().id;
        let second = stores.tasks.create(SHOP, "Second", "").unwrap().id;

        stores
            .conversations
            .record(build_of(first), "s1", Path::new(SHOP))
            .unwrap();

        assert_eq!(stores.conversations.of_task(second).unwrap(), vec![]);
    }

    #[test]
    fn a_conversation_of_an_unknown_task_is_refused() {
        let stores = stores();

        let refused = stores
            .conversations
            .insert(build_of(TaskId(42)), "s1", Path::new(SHOP));

        assert!(matches!(refused, Err(TaskError::UnknownTask(TaskId(42)))));
    }

    #[test]
    fn a_removed_project_takes_the_conversations_of_its_tasks_with_it() {
        let stores = stores();
        let task = stores.tasks.create(SHOP, "Fix", "").unwrap().id;
        stores
            .conversations
            .record(build_of(task), "s1", Path::new(SHOP))
            .unwrap();

        stores.projects.remove(SHOP).unwrap();

        assert_eq!(stores.conversations.of_task(task).unwrap(), vec![]);
    }

    #[test]
    fn a_conversation_stored_with_an_unknown_kind_is_an_error() {
        let stores = stores();
        let task = stores.tasks.create(SHOP, "Fix", "").unwrap().id;
        stores
            .conversations
            .record(build_of(task), "s1", Path::new(SHOP))
            .unwrap();
        stores
            .conversations
            .database
            .connection()
            .execute("UPDATE conversations SET kind = 'chat'", [])
            .unwrap();

        assert!(matches!(
            stores.conversations.of_task(task),
            Err(TaskError::Storage(_))
        ));
    }
}
