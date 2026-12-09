const SEPARATORS: [char; 2] = ['/', '\\'];

#[cfg_attr(
    feature = "bindings",
    derive(serde::Serialize, specta::Type),
    serde(rename_all = "camelCase")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: String,
    pub name: String,
}

impl Project {
    pub fn at(path: &str) -> Self {
        let path = normalized(path);
        let name = path
            .rsplit(SEPARATORS)
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or(&path)
            .to_owned();
        Self { path, name }
    }
}

fn normalized(path: &str) -> String {
    let trimmed = path.trim_end_matches(SEPARATORS);
    match path[trimmed.len()..].chars().next() {
        Some(separator) if is_root(trimmed) => format!("{trimmed}{separator}"),
        _ => trimmed.to_owned(),
    }
}

fn is_root(trimmed: &str) -> bool {
    let mut characters = trimmed.chars();
    match (characters.next(), characters.next(), characters.next()) {
        (None, _, _) => true,
        (Some(drive), Some(':'), None) => drive.is_ascii_alphabetic(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_named_after_its_folder() {
        assert_eq!(Project::at("/code/julka").name, "julka");
    }

    #[test]
    fn a_trailing_separator_does_not_hide_the_name() {
        assert_eq!(Project::at("/code/sylius/").name, "sylius");
    }

    #[test]
    fn a_root_folder_is_named_after_its_whole_path() {
        assert_eq!(Project::at("/").name, "/");
    }

    #[test]
    fn a_project_keeps_the_path_it_was_given() {
        assert_eq!(Project::at("/code/julka").path, "/code/julka");
    }

    #[test]
    fn a_trailing_separator_is_dropped_from_the_path() {
        assert_eq!(Project::at("/code/julka/").path, "/code/julka");
        assert_eq!(Project::at("C:\\code\\julka\\").path, "C:\\code\\julka");
    }

    #[test]
    fn the_root_folder_keeps_its_separator() {
        assert_eq!(Project::at("/").path, "/");
    }

    #[test]
    fn a_root_written_with_extra_separators_is_the_same_root() {
        assert_eq!(Project::at("//").path, "/");
        assert_eq!(Project::at("C:\\\\").path, "C:\\");
    }

    #[test]
    fn only_a_letter_followed_by_a_colon_is_a_drive() {
        assert_eq!(Project::at("1:\\").path, "1:");
    }

    #[test]
    fn a_drive_root_keeps_its_separator() {
        assert_eq!(Project::at("C:\\").path, "C:\\");
        assert_eq!(Project::at("C:\\").name, "C:\\");
    }
}
