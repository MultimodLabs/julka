use std::path::Path;
use std::process::Command;

pub(crate) fn git(dir: &Path, args: &[&str]) {
    let environment_without_git_settings =
        std::env::vars_os().filter(|(name, _)| !name.to_string_lossy().starts_with("GIT_"));
    let status = Command::new("git")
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
        .unwrap();
    assert!(status.status.success(), "{status:?}");
}
