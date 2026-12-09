pub mod agent;
pub mod process;
pub mod projects;
pub mod providers;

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
