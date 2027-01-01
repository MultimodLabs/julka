use crate::agent::ConversationKind;
use crate::tasks::Task;

pub fn first_prompt(kind: ConversationKind, task: &Task) -> String {
    match kind {
        ConversationKind::Build => build(task),
    }
}

fn build(task: &Task) -> String {
    match task.objective.trim() {
        "" => format!("Your task: {}", task.title),
        objective => format!("Your task: {}\n\nObjective:\n{objective}", task.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{Position, TaskId};

    fn task(title: &str, objective: &str) -> Task {
        Task::new(
            TaskId(1),
            title,
            objective,
            Position::between(None, None).unwrap(),
        )
    }

    #[test]
    fn a_build_starts_from_the_title_and_the_objective() {
        let prompt = first_prompt(
            ConversationKind::Build,
            &task("Fix the cart", "Totals ignore discounts"),
        );

        assert_eq!(
            prompt,
            "Your task: Fix the cart\n\nObjective:\nTotals ignore discounts"
        );
    }

    #[test]
    fn a_build_without_objective_starts_from_the_title_alone() {
        let prompt = first_prompt(ConversationKind::Build, &task("Fix the cart", "  "));

        assert_eq!(prompt, "Your task: Fix the cart");
    }
}
