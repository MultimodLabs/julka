use crate::agent::UserPrompt;
use crate::providers::claude;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Transcript {
    #[default]
    Plain,
    Claude,
}

impl Transcript {
    pub fn read(self, raw: &str) -> UserPrompt {
        match self {
            Self::Plain => UserPrompt::plain(raw),
            Self::Claude => claude::read_prompt(raw),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_transcript_keeps_what_the_user_said() {
        assert_eq!(
            Transcript::Plain.read("[Request interrupted by user]ok"),
            UserPrompt::plain("[Request interrupted by user]ok")
        );
    }

    #[test]
    fn a_claude_transcript_reads_the_claude_markers() {
        assert!(
            Transcript::Claude
                .read("[Request interrupted by user]ok")
                .interrupted
        );
    }
}
