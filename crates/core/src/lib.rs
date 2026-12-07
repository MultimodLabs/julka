//! Julka core: business logic (tasks, accounts, agents, worktrees).
//! Must not depend on Tauri.

/// Placeholder until the first real feature lands.
pub fn greet(name: &str) -> String {
    format!("Hello, {name}! You've been greeted from julka-core!")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greet_includes_name() {
        assert_eq!(
            greet("Julien"),
            "Hello, Julien! You've been greeted from julka-core!"
        );
    }
}
