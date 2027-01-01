use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;
use tokio::time::{Duration, timeout};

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

pub(crate) fn temp_file() -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("julka.db");
    (folder, file)
}

pub(crate) async fn wait_until(mut condition: impl FnMut() -> bool) {
    timeout(Duration::from_secs(5), async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("condition never became true");
}
