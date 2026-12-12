use std::path::{Path, PathBuf};

const SLUG_LIMIT: usize = 40;
const WORKTREES: &str = "worktrees";

pub fn ticket_branch(prefix: &str, number: u32, title: &str) -> String {
    let words = short(&slug::slugify(title));
    if words.is_empty() {
        format!("{prefix}/#{number}")
    } else {
        format!("{prefix}/#{number}-{words}")
    }
}

pub fn worktree_path(project: &Path, branch: &str) -> PathBuf {
    let parent = project.parent().unwrap_or(project);
    let name = project.file_name().unwrap_or_default();
    parent
        .join(WORKTREES)
        .join(name)
        .join(slug::slugify(branch))
}

pub fn ticket_of(branch: &str) -> Option<u32> {
    let (_, rest) = branch.split_once("/#")?;
    let digits = rest.split('-').next()?;
    digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse().ok())
        .flatten()
}

fn short(slug: &str) -> String {
    let words: Vec<&str> = slug
        .split('-')
        .scan(0, |length, word| {
            *length += word.len() + 1;
            (*length <= SLUG_LIMIT + 1).then_some(word)
        })
        .collect();
    if words.is_empty() {
        slug.chars().take(SLUG_LIMIT).collect()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_branch_carries_its_number_and_title() {
        assert_eq!(
            ticket_branch("fix", 58846, "Validate credit memo amount"),
            "fix/#58846-validate-credit-memo-amount"
        );
    }

    #[test]
    fn a_ticket_branch_is_plain_ascii() {
        assert_eq!(
            ticket_branch("feat", 1, "Créer un avoir à l'été !"),
            "feat/#1-creer-un-avoir-a-l-ete"
        );
    }

    #[test]
    fn a_long_title_is_cut_between_words() {
        assert_eq!(
            ticket_branch(
                "fix",
                2,
                "Spread Top Selling recommendations by discipline share and keep the order stable"
            ),
            "fix/#2-spread-top-selling-recommendations-by"
        );
    }

    #[test]
    fn a_ticket_without_a_title_is_named_by_its_number() {
        assert_eq!(ticket_branch("fix", 7, "  "), "fix/#7");
    }

    #[test]
    fn worktrees_live_beside_the_project() {
        assert_eq!(
            worktree_path(Path::new("/code/shop"), "fix/#58846-credit-memo"),
            PathBuf::from("/code/worktrees/shop/fix-58846-credit-memo")
        );
    }

    #[test]
    fn a_title_starting_with_a_very_long_word_keeps_its_start() {
        assert_eq!(
            ticket_branch(
                "fix",
                12,
                "SyliusCoreBundleDependencyInjectionCompilerPassBroken crash"
            ),
            "fix/#12-syliuscorebundledependencyinjectioncompi"
        );
    }

    #[test]
    fn a_ticket_branch_tells_its_ticket() {
        assert_eq!(ticket_of("fix/#450-twighooks-rfc"), Some(450));
    }

    #[test]
    fn a_ticket_branch_without_a_title_tells_its_ticket() {
        assert_eq!(ticket_of("feat/#12"), Some(12));
    }

    #[test]
    fn a_ticket_branch_names_tell_the_ticket_they_were_given() {
        assert_eq!(
            ticket_of(&ticket_branch("fix", 58846, "Validate credit memo")),
            Some(58846)
        );
    }

    #[test]
    fn a_branch_outside_the_convention_tells_no_ticket() {
        for branch in [
            "main",
            "fix/450-x",
            "fix/#-x",
            "fix/#45a-x",
            "fix/#+45-x",
            "#450-x",
        ] {
            assert_eq!(ticket_of(branch), None, "{branch}");
        }
    }
}
