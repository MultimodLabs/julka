use std::fmt;

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(
        tag = "type",
        rename_all = "snake_case",
        rename_all_fields = "camelCase"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    InvalidJson { reason: String, line_start: String },
}

const LINE_START_LENGTH: usize = 80;

impl DecodeError {
    pub fn invalid_json(reason: impl Into<String>, line: &str) -> Self {
        Self::InvalidJson {
            reason: reason.into(),
            line_start: shorten(line),
        }
    }
}

fn shorten(line: &str) -> String {
    match line.char_indices().nth(LINE_START_LENGTH) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_owned(),
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson { reason, line_start } => {
                write!(formatter, "invalid JSON ({reason}) in line: {line_start}")
            }
        }
    }
}

impl std::error::Error for DecodeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_json_error_shows_the_reason_and_the_line() {
        let error = DecodeError::invalid_json("expected value", "Warning: hook failed");
        assert_eq!(
            error.to_string(),
            "invalid JSON (expected value) in line: Warning: hook failed"
        );
    }

    #[test]
    fn invalid_json_error_shortens_long_lines() {
        let line = "x".repeat(200);

        let error = DecodeError::invalid_json("expected value", &line);

        assert_eq!(
            error,
            DecodeError::InvalidJson {
                reason: "expected value".into(),
                line_start: format!("{}…", "x".repeat(80)),
            }
        );
    }
}
