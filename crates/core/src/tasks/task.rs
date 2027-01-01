use crate::tasks::Position;

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, serde::Deserialize, specta::Type)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TaskId(pub u32);

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, serde::Deserialize, specta::Type),
    serde(rename_all = "snake_case")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Todo,
    InProgress,
    InReview,
    Done,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketLink {
    pub number: u32,
    pub url: String,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub objective: String,
    pub stage: Stage,
    #[cfg_attr(feature = "bindings", serde(skip))]
    pub position: Position,
    pub archived: bool,
    pub ticket: Option<TicketLink>,
}

impl Task {
    pub fn new(id: TaskId, title: &str, objective: &str, position: Position) -> Self {
        Self {
            id,
            title: title.to_string(),
            objective: objective.to_string(),
            stage: Stage::Todo,
            position,
            archived: false,
            ticket: None,
        }
    }

    pub fn moved_to(self, stage: Stage, position: Position) -> Self {
        Self {
            stage,
            position,
            ..self
        }
    }

    pub fn archive(self) -> Self {
        Self {
            archived: true,
            ..self
        }
    }

    pub fn unarchive(self) -> Self {
        Self {
            archived: false,
            ..self
        }
    }
}

pub fn column(tasks: &[Task], stage: Stage) -> Vec<&Task> {
    in_order(
        tasks
            .iter()
            .filter(|task| !task.archived && task.stage == stage),
    )
}

pub fn archived(tasks: &[Task]) -> Vec<&Task> {
    in_order(tasks.iter().filter(|task| task.archived))
}

fn in_order<'a>(tasks: impl Iterator<Item = &'a Task>) -> Vec<&'a Task> {
    let mut ordered: Vec<&Task> = tasks.collect();
    ordered.sort_by(|a, b| (&a.position, a.id.0).cmp(&(&b.position, b.id.0)));
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGES: [Stage; 4] = [Stage::Todo, Stage::InProgress, Stage::InReview, Stage::Done];

    fn after(position: &Position) -> Position {
        Position::between(Some(position), None).unwrap()
    }

    fn first() -> Position {
        Position::between(None, None).unwrap()
    }

    fn task(id: u32, position: Position) -> Task {
        Task::new(TaskId(id), &format!("Task {id}"), "", position)
    }

    fn ids(tasks: Vec<&Task>) -> Vec<u32> {
        tasks.iter().map(|task| task.id.0).collect()
    }

    #[test]
    fn a_new_task_is_to_do_and_not_archived() {
        let created = Task::new(TaskId(1), "Fix the cart", "Totals are wrong", first());

        assert_eq!(created.title, "Fix the cart");
        assert_eq!(created.objective, "Totals are wrong");
        assert_eq!(created.stage, Stage::Todo);
        assert!(!created.archived);
    }

    #[test]
    fn a_task_moves_from_any_stage_to_any_stage() {
        for from in STAGES {
            for to in STAGES {
                let start = task(1, first()).moved_to(from, first());

                let moved = start.moved_to(to, first());

                assert_eq!(moved.stage, to, "from {from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_moved_task_takes_its_new_place() {
        let place = after(&first());

        let moved = task(1, first()).moved_to(Stage::InProgress, place.clone());

        assert_eq!(moved.position, place);
    }

    #[test]
    fn a_task_is_archived_from_any_stage() {
        for stage in STAGES {
            let archived = task(1, first()).moved_to(stage, first()).archive();

            assert!(archived.archived, "from {stage:?}");
        }
    }

    #[test]
    fn an_unarchived_task_returns_to_its_stage() {
        let in_review = task(1, first()).moved_to(Stage::InReview, first());

        let back = in_review.archive().unarchive();

        assert_eq!(back.stage, Stage::InReview);
        assert!(!back.archived);
    }

    #[test]
    fn a_column_lists_its_tasks_in_order() {
        let one = first();
        let three = after(&one);
        let two = Position::between(Some(&one), Some(&three)).unwrap();
        let tasks = [task(3, three), task(1, one), task(2, two)];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1, 2, 3]);
    }

    #[test]
    fn tasks_at_the_same_place_are_listed_by_id() {
        let tasks = [task(2, first()), task(1, first())];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1, 2]);
    }

    #[test]
    fn a_column_leaves_out_tasks_of_other_stages() {
        let one = first();
        let tasks = [
            task(1, one.clone()),
            task(2, after(&one)).moved_to(Stage::Done, one),
        ];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1]);
        assert_eq!(ids(column(&tasks, Stage::Done)), vec![2]);
    }

    #[test]
    fn a_task_moved_between_two_others_is_listed_between_them() {
        let one = first();
        let two = after(&one);
        let three = after(&two);
        let between = Position::between(Some(&one), Some(&two)).unwrap();
        let tasks = [
            task(1, one),
            task(2, two),
            task(3, three).moved_to(Stage::Todo, between),
        ];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1, 3, 2]);
    }

    #[test]
    fn an_archived_task_leaves_its_column_for_the_archive() {
        let one = first();
        let tasks = [task(1, one.clone()), task(2, after(&one)).archive()];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1]);
        assert_eq!(ids(archived(&tasks)), vec![2]);
    }

    #[test]
    fn an_unarchived_task_is_back_in_its_column_at_its_place() {
        let one = first();
        let two = after(&one);
        let three = after(&two);
        let tasks = [
            task(1, one),
            task(2, two).archive().unarchive(),
            task(3, three),
        ];

        assert_eq!(ids(column(&tasks, Stage::Todo)), vec![1, 2, 3]);
    }
}
