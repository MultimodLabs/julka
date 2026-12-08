use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentLaunch {
    pub working_dir: PathBuf,
    pub account_home: Option<PathBuf>,
    pub model: Option<String>,
    pub resume_session: Option<String>,
}

impl AgentLaunch {
    pub fn in_dir(working_dir: impl Into<PathBuf>) -> Self {
        Self {
            working_dir: working_dir.into(),
            account_home: None,
            model: None,
            resume_session: None,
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
                working_dir: PathBuf::from("/repo"),
                account_home: None,
                model: None,
                resume_session: None,
            }
        );
    }
}
