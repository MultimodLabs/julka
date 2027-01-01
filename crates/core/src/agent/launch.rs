use std::path::PathBuf;

use crate::agent::Owner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentLaunch {
    pub project: PathBuf,
    pub working_dir: PathBuf,
    pub account_home: Option<PathBuf>,
    pub model: Option<String>,
    pub resume_session: Option<String>,
    pub owner: Option<Owner>,
}

impl AgentLaunch {
    pub fn in_dir(working_dir: impl Into<PathBuf>) -> Self {
        let working_dir = working_dir.into();
        Self {
            project: working_dir.clone(),
            working_dir,
            account_home: None,
            model: None,
            resume_session: None,
            owner: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::AgentLaunch;

    #[test]
    fn a_launch_only_needs_a_working_directory() {
        assert_eq!(
            AgentLaunch::in_dir("/repo"),
            AgentLaunch {
                project: PathBuf::from("/repo"),
                working_dir: PathBuf::from("/repo"),
                account_home: None,
                model: None,
                resume_session: None,
                owner: None,
            }
        );
    }
}
