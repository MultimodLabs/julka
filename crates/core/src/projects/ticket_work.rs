use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{TicketBranch, Worktree, branch_place, ticket_of};

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketWork {
    pub ticket: u32,
    pub branch: String,
    pub title: Option<String>,
    pub worktree: Option<PathBuf>,
}

pub fn ticket_work(
    project: &Path,
    links: Vec<TicketBranch>,
    worktrees: &[Worktree],
) -> Vec<TicketWork> {
    let mut work: Vec<TicketWork> = links
        .into_iter()
        .filter_map(|link| linked_work(project, link, worktrees))
        .collect();
    let mut known: HashSet<u32> = work.iter().map(|work| work.ticket).collect();
    work.extend(
        worktrees
            .iter()
            .filter_map(named_work)
            .filter(|work| known.insert(work.ticket)),
    );
    work.sort_by_key(|work| work.ticket);
    work
}

fn linked_work(project: &Path, link: TicketBranch, worktrees: &[Worktree]) -> Option<TicketWork> {
    let worktree = worktrees
        .iter()
        .find(|worktree| worktree.branch.as_deref() == Some(link.branch.as_str()))
        .map(|worktree| worktree.path.clone());
    let known = worktree.is_some() || branch_place(project, &link.branch).is_some();
    known.then_some(TicketWork {
        ticket: link.ticket,
        branch: link.branch,
        title: link.title,
        worktree,
    })
}

fn named_work(worktree: &Worktree) -> Option<TicketWork> {
    let branch = worktree.branch.as_deref()?;
    Some(TicketWork {
        ticket: ticket_of(branch)?,
        branch: branch.to_string(),
        title: None,
        worktree: Some(worktree.path.clone()),
    })
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::testing::git;

    fn project() -> (TempDir, PathBuf) {
        let root = TempDir::new().unwrap();
        let project = root.path().canonicalize().unwrap().join("shop");
        std::fs::create_dir(&project).unwrap();
        git(&project, &["init", "-q", "-b", "main"]);
        git(&project, &["commit", "-q", "--allow-empty", "-m", "start"]);
        (root, project)
    }

    fn link(ticket: u32, branch: &str) -> TicketBranch {
        TicketBranch {
            ticket,
            branch: branch.into(),
            title: Some(format!("Ticket {ticket}")),
        }
    }

    fn checkout(path: &Path, branch: &str) -> Worktree {
        Worktree {
            path: path.to_path_buf(),
            branch: Some(branch.into()),
            main: false,
        }
    }

    #[test]
    fn a_ticket_with_a_checkout_works_in_it() {
        let (_root, project) = project();
        git(&project, &["branch", "fix/#1-cart"]);
        let worktree = project.with_file_name("fix-1-cart");

        let work = ticket_work(
            &project,
            vec![link(1, "fix/#1-cart")],
            &[checkout(&worktree, "fix/#1-cart")],
        );

        assert_eq!(
            work,
            vec![TicketWork {
                ticket: 1,
                branch: "fix/#1-cart".into(),
                title: Some("Ticket 1".into()),
                worktree: Some(worktree),
            }]
        );
    }

    #[test]
    fn a_ticket_whose_branch_is_left_without_a_checkout_has_no_worktree() {
        let (_root, project) = project();
        git(&project, &["branch", "fix/#1-cart"]);

        let work = ticket_work(&project, vec![link(1, "fix/#1-cart")], &[]);

        assert_eq!(
            work,
            vec![TicketWork {
                ticket: 1,
                branch: "fix/#1-cart".into(),
                title: Some("Ticket 1".into()),
                worktree: None,
            }]
        );
    }

    #[test]
    fn a_ticket_whose_branch_is_gone_is_forgotten() {
        let (_root, project) = project();

        assert_eq!(
            ticket_work(&project, vec![link(1, "fix/#1-cart")], &[]),
            vec![]
        );
    }

    #[test]
    fn a_checkout_of_another_branch_is_not_the_ticket_s() {
        let (_root, project) = project();
        git(&project, &["branch", "fix/#1-cart"]);
        let other = project.with_file_name("other");

        let work = ticket_work(
            &project,
            vec![link(1, "fix/#1-cart")],
            &[checkout(&other, "fix/#2-other")],
        );

        assert_eq!(work[0].worktree, None);
    }

    #[test]
    fn a_checkout_named_after_a_ticket_is_that_ticket_s_work() {
        let (_root, project) = project();
        let worktree = project.with_file_name("fix-450-hooks");

        let work = ticket_work(&project, vec![], &[checkout(&worktree, "fix/#450-hooks")]);

        assert_eq!(
            work,
            vec![TicketWork {
                ticket: 450,
                branch: "fix/#450-hooks".into(),
                title: None,
                worktree: Some(worktree),
            }]
        );
    }

    #[test]
    fn a_linked_ticket_ignores_checkouts_merely_named_after_it() {
        let (_root, project) = project();
        git(&project, &["branch", "fix/#450-hooks"]);
        let other = project.with_file_name("fix-450-other");

        let work = ticket_work(
            &project,
            vec![link(450, "fix/#450-hooks")],
            &[checkout(&other, "fix/#450-other")],
        );

        assert_eq!(
            work,
            vec![TicketWork {
                ticket: 450,
                branch: "fix/#450-hooks".into(),
                title: Some("Ticket 450".into()),
                worktree: None,
            }]
        );
    }

    #[test]
    fn tickets_are_given_in_order_of_number() {
        let (_root, project) = project();
        git(&project, &["branch", "fix/#450-hooks"]);
        let worktree = project.with_file_name("fix-12-typo");

        let work = ticket_work(
            &project,
            vec![link(450, "fix/#450-hooks")],
            &[checkout(&worktree, "fix/#12-typo")],
        );

        assert_eq!(
            work.iter().map(|work| work.ticket).collect::<Vec<_>>(),
            vec![12, 450]
        );
    }
}
