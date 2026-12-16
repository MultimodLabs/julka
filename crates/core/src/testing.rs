use std::path::Path;
use std::process::{Command, Output};

pub(crate) fn git(dir: &Path, args: &[&str]) {
    let output = git_output(dir, args);
    assert!(output.status.success(), "{output:?}");
}

pub(crate) fn git_output(dir: &Path, args: &[&str]) -> Output {
    let environment_without_git_settings =
        std::env::vars_os().filter(|(name, _)| !name.to_string_lossy().starts_with("GIT_"));
    Command::new("git")
        .env_clear()
        .envs(environment_without_git_settings)
        .args([
            "-c",
            "user.name=Julka",
            "-c",
            "user.email=julka@example.com",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

pub(crate) fn head_of(repository: &Path, reference: &str) -> String {
    let output = git_output(repository, &["rev-parse", reference]);
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}
