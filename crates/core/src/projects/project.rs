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
        let trimmed = path.trim_end_matches(SEPARATORS);
        let path = if trimmed.is_empty() { path } else { trimmed };
        let name = path
            .rsplit(SEPARATORS)
            .next()
            .filter(|name| !name.is_empty());
        Self {
            path: path.to_owned(),
            name: name.unwrap_or(path).to_owned(),
        }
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
}
