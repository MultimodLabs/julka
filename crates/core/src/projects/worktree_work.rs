use super::{TicketBranch, Worktree, ticket_of};

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketLabel {
    pub number: u32,
    pub title: Option<String>,
}

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeWork {
    pub worktree: Worktree,
    pub ticket: Option<TicketLabel>,
}

pub fn worktree_work(links: &[TicketBranch], worktrees: Vec<Worktree>) -> Vec<WorktreeWork> {
    worktrees
        .into_iter()
        .map(|worktree| WorktreeWork {
            ticket: worktree
                .branch
                .as_deref()
                .and_then(|branch| ticket_on(links, branch)),
            worktree,
        })
        .collect()
}

fn ticket_on(links: &[TicketBranch], branch: &str) -> Option<TicketLabel> {
    links
        .iter()
        .find(|link| link.branch == branch)
        .map(|link| TicketLabel {
            number: link.ticket,
            title: link.title.clone(),
        })
        .or_else(|| {
            ticket_of(branch).map(|number| TicketLabel {
                number,
                title: None,
            })
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn link(ticket: u32, branch: &str) -> TicketBranch {
        TicketBranch {
            ticket,
            branch: branch.into(),
            title: Some(format!("Ticket {ticket}")),
        }
    }

    fn checkout(path: &str, branch: Option<&str>) -> Worktree {
        Worktree {
            path: Path::new(path).to_path_buf(),
            branch: branch.map(Into::into),
            main: false,
        }
    }

    fn tickets(work: &[WorktreeWork]) -> Vec<Option<TicketLabel>> {
        work.iter().map(|work| work.ticket.clone()).collect()
    }

    #[test]
    fn every_worktree_is_listed_in_git_order() {
        let worktrees = vec![
            checkout("/shop", Some("main")),
            checkout("/rosy-dune", Some("rosy-dune")),
            checkout("/detached", None),
        ];

        let work = worktree_work(&[], worktrees.clone());

        assert_eq!(
            work.into_iter()
                .map(|work| work.worktree)
                .collect::<Vec<_>>(),
            worktrees
        );
    }

    #[test]
    fn a_worktree_on_a_linked_branch_works_on_that_ticket() {
        let work = worktree_work(
            &[link(431, "fix/#431-entry")],
            vec![checkout("/fix-431", Some("fix/#431-entry"))],
        );

        assert_eq!(
            tickets(&work),
            vec![Some(TicketLabel {
                number: 431,
                title: Some("Ticket 431".into()),
            })]
        );
    }

    #[test]
    fn a_worktree_named_after_a_ticket_works_on_it_without_a_title() {
        let work = worktree_work(&[], vec![checkout("/fix-450", Some("fix/#450-hooks"))]);

        assert_eq!(
            tickets(&work),
            vec![Some(TicketLabel {
                number: 450,
                title: None,
            })]
        );
    }

    #[test]
    fn a_link_wins_over_the_name_of_the_branch() {
        let work = worktree_work(
            &[link(7, "fix/#450-hooks")],
            vec![checkout("/fix-450", Some("fix/#450-hooks"))],
        );

        assert_eq!(
            tickets(&work)[0].as_ref().map(|ticket| ticket.number),
            Some(7)
        );
    }

    #[test]
    fn a_worktree_off_any_ticket_has_none() {
        let work = worktree_work(
            &[link(431, "fix/#431-entry")],
            vec![
                checkout("/rosy-dune", Some("rosy-dune")),
                checkout("/detached", None),
            ],
        );

        assert_eq!(tickets(&work), vec![None, None]);
    }
}
