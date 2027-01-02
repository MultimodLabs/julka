use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::task::JoinHandle;
use tokio::time::timeout;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

const REPOSITORY_SETTINGS: [&str; 16] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_INTERNAL_SUPER_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

pub async fn run_to_end(
    program: &str,
    args: &[&OsStr],
    cwd: &Path,
    env: &[(&str, &str)],
) -> io::Result<CommandOutput> {
    let mut command = Command::new(find_program(program, None, cwd));
    for setting in REPOSITORY_SETTINGS {
        command.env_remove(setting);
    }
    command
        .args(args)
        .envs(env.iter().copied())
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut wrapped = CommandWrap::from(command);
    contain_away_from_terminal(&mut wrapped);
    wrapped.wrap(KillOnDrop);
    let output = Box::into_pin(wrapped.spawn()?.wait_with_output()).await?;
    Ok(CommandOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

pub trait AgentHandle: Send + 'static {
    fn error_output(&self) -> Vec<String>;
    fn has_exited(&mut self) -> bool;
    fn stop(&mut self) -> impl Future<Output = io::Result<()>> + Send;
}

const KEPT_ERROR_LINES: usize = 20;
const READER_GRACE: Duration = Duration::from_millis(500);

pub struct SystemProcessRunner {
    stop_grace: Duration,
}

impl Default for SystemProcessRunner {
    fn default() -> Self {
        Self::with_stop_grace(Duration::from_secs(3))
    }
}

impl SystemProcessRunner {
    pub fn with_stop_grace(stop_grace: Duration) -> Self {
        Self { stop_grace }
    }

    pub(crate) fn spawn(
        &self,
        command: &CommandSpec,
    ) -> io::Result<(ProcessTree, ChildStdin, ChildStdout)> {
        let mut child = agent_command(command).spawn()?;
        let stdin = child.stdin().take().expect("stdin is piped");
        let stdout = child.stdout().take().expect("stdout is piped");
        let stderr = child.stderr().take().expect("stderr is piped");
        let error_output = Arc::new(Mutex::new(VecDeque::new()));
        let error_reader = tokio::spawn(keep_last_lines(
            BufReader::new(stderr),
            error_output.clone(),
        ));
        let tree = ProcessTree {
            child,
            error_output,
            error_reader,
            stop_grace: self.stop_grace,
            stopped: false,
        };
        Ok((tree, stdin, stdout))
    }
}

fn agent_command(command: &CommandSpec) -> CommandWrap {
    let mut agent = Command::new(resolve_program(command));
    agent
        .args(&command.args)
        .envs(command.env.iter().map(|(key, value)| (key, value)))
        .current_dir(&command.cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut wrapped = CommandWrap::from(agent);
    contain_process_tree(&mut wrapped);
    wrapped.wrap(KillOnDrop);
    wrapped
}

#[cfg(unix)]
fn contain_process_tree(command: &mut CommandWrap) {
    command.wrap(process_wrap::tokio::ProcessGroup::leader());
}

#[cfg(windows)]
fn contain_process_tree(command: &mut CommandWrap) {
    command.wrap(process_wrap::tokio::JobObject);
}

#[cfg(unix)]
fn contain_away_from_terminal(command: &mut CommandWrap) {
    command.wrap(process_wrap::tokio::ProcessSession);
}

#[cfg(windows)]
fn contain_away_from_terminal(command: &mut CommandWrap) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    contain_process_tree(command);
    command.wrap(process_wrap::tokio::CreationFlags(CREATE_NO_WINDOW));
}

fn resolve_program(command: &CommandSpec) -> PathBuf {
    let path = command
        .env
        .iter()
        .find(|(key, _)| is_path_variable(key))
        .map(|(_, value)| value.into());
    find_program(&command.program, path, &command.cwd)
}

fn find_program(program: &str, path: Option<OsString>, cwd: &Path) -> PathBuf {
    let path = path.or_else(|| std::env::var_os("PATH"));
    which::which_in(program, path, cwd).unwrap_or_else(|_| program.into())
}

#[cfg(unix)]
fn is_path_variable(key: &str) -> bool {
    key == "PATH"
}

#[cfg(windows)]
fn is_path_variable(key: &str) -> bool {
    key.eq_ignore_ascii_case("PATH")
}

async fn keep_last_lines(
    mut reader: impl AsyncBufRead + Unpin,
    kept: Arc<Mutex<VecDeque<String>>>,
) {
    while let Ok(Some(line)) = read_lossy_line(&mut reader).await {
        let mut kept = kept.lock().expect("error output lock");
        if kept.len() == KEPT_ERROR_LINES {
            kept.pop_front();
        }
        kept.push_back(line);
    }
}

async fn read_lossy_line(reader: &mut (impl AsyncBufRead + Unpin)) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    if reader.read_until(b'\n', &mut bytes).await? == 0 {
        return Ok(None);
    }
    let line = String::from_utf8_lossy(&bytes);
    Ok(Some(line.trim_end_matches(['\n', '\r']).to_owned()))
}

#[cfg(unix)]
fn already_gone(error: io::Error) -> io::Result<()> {
    matches!(error.raw_os_error(), Some(libc::ESRCH | libc::EPERM))
        .then_some(())
        .ok_or(error)
}

#[cfg(windows)]
fn already_gone(error: io::Error) -> io::Result<()> {
    Err(error)
}

pub struct ProcessTree {
    child: Box<dyn ChildWrapper>,
    error_output: Arc<Mutex<VecDeque<String>>>,
    error_reader: JoinHandle<()>,
    stop_grace: Duration,
    stopped: bool,
}

impl AgentHandle for ProcessTree {
    fn error_output(&self) -> Vec<String> {
        self.error_output
            .lock()
            .expect("error output lock")
            .iter()
            .cloned()
            .collect()
    }

    fn has_exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    async fn stop(&mut self) -> io::Result<()> {
        if self.stopped {
            return Ok(());
        }
        let half_grace = self.stop_grace / 2;
        if !self.exits_within(half_grace).await {
            self.ask_to_terminate()?;
            self.exits_within(half_grace).await;
        }
        self.end().await?;
        self.stopped = true;
        self.finish_reading_errors().await;
        Ok(())
    }
}

impl ProcessTree {
    async fn finish_reading_errors(&mut self) {
        let _ = timeout(READER_GRACE, &mut self.error_reader).await;
    }

    async fn exits_within(&mut self, grace: Duration) -> bool {
        matches!(
            timeout(grace, self.child.inner_mut().wait()).await,
            Ok(Ok(_))
        )
    }

    fn ask_to_terminate(&self) -> io::Result<()> {
        #[cfg(unix)]
        self.child.signal(libc::SIGTERM).or_else(already_gone)?;
        Ok(())
    }

    async fn end(&mut self) -> io::Result<()> {
        self.child.start_kill().or_else(already_gone)?;
        self.child.wait().await.map(drop)
    }
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        if !self.stopped {
            let _ = self.child.start_kill();
        }
        self.error_reader.abort();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::Instant;

    use super::*;

    fn runner() -> SystemProcessRunner {
        SystemProcessRunner::with_stop_grace(Duration::from_millis(400))
    }

    fn spec(program: &str, args: &[&str]) -> CommandSpec {
        CommandSpec {
            program: program.into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            env: vec![],
            cwd: std::env::temp_dir(),
        }
    }

    fn shell(script: &str) -> CommandSpec {
        spec("sh", &["-c", script])
    }

    fn started(command: &CommandSpec) -> ProcessTree {
        let (tree, _input, _output) = runner().spawn(command).unwrap();
        tree
    }

    async fn first_line(command: &CommandSpec) -> String {
        let (_tree, _input, output) = runner().spawn(command).unwrap();
        read_lossy_line(&mut BufReader::new(output))
            .await
            .unwrap()
            .unwrap()
    }

    async fn error_output_once_stopped(command: &CommandSpec) -> Vec<String> {
        let mut tree = started(command);
        tree.stop().await.unwrap();
        tree.error_output()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("julka-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn executable(dir: &Path, name: &str, script: &str) {
        let path = dir.join(name);
        fs::write(&path, script).unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&path)
            .status()
            .unwrap();
    }

    fn is_running(pid: &str) -> bool {
        std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    async fn wait_until(mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(Instant::now() < deadline, "condition never became true");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn read_file(path: &Path) -> String {
        wait_until(|| fs::read_to_string(path).is_ok_and(|content| !content.trim().is_empty()))
            .await;
        fs::read_to_string(path).unwrap().trim().to_owned()
    }

    #[tokio::test]
    async fn the_program_gets_its_environment() {
        let command = CommandSpec {
            env: vec![("JULKA_ACCOUNT".into(), "claude-b".into())],
            ..shell("echo $JULKA_ACCOUNT")
        };

        assert_eq!(first_line(&command).await, "claude-b");
    }

    #[tokio::test]
    async fn a_program_that_ended_has_exited() {
        let mut tree = started(&shell("exit 0"));

        wait_until(|| tree.has_exited()).await;
    }

    #[tokio::test]
    async fn a_running_program_has_not_exited() {
        let mut tree = started(&spec("sleep", &["5"]));

        assert!(!tree.has_exited());
        tree.stop().await.unwrap();
    }

    #[tokio::test]
    async fn the_program_runs_in_its_working_directory() {
        let dir = temp_dir("cwd");
        fs::write(dir.join("marker.txt"), "inside\n").unwrap();
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec("cat", &["marker.txt"])
        };

        assert_eq!(first_line(&command).await, "inside");
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_program_is_found_relative_to_its_working_directory() {
        let dir = temp_dir("relative");
        executable(&dir, "tool.sh", "#!/bin/sh\necho from-tool\n");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec("./tool.sh", &[])
        };

        assert_eq!(first_line(&command).await, "from-tool");
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_program_is_found_in_the_path_given_to_it() {
        let dir = temp_dir("path");
        executable(&dir, "julka-test-tool", "#!/bin/sh\necho from-path\n");
        let command = CommandSpec {
            env: vec![("PATH".into(), format!("{}:/usr/bin:/bin", dir.display()))],
            ..spec("julka-test-tool", &[])
        };

        assert_eq!(first_line(&command).await, "from-path");
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_missing_program_cannot_start() {
        assert!(
            runner()
                .spawn(&spec("julka-program-that-does-not-exist", &[]))
                .is_err()
        );
    }

    #[tokio::test]
    async fn error_output_is_kept_once_the_program_is_stopped() {
        assert_eq!(
            error_output_once_stopped(&shell("echo 'Not logged in' >&2")).await,
            ["Not logged in"]
        );
    }

    #[tokio::test]
    async fn error_output_that_is_not_utf8_is_still_kept() {
        assert_eq!(
            error_output_once_stopped(&shell(r"printf '\377bad\n' >&2; echo good >&2")).await,
            ["\u{FFFD}bad", "good"]
        );
    }

    #[tokio::test]
    async fn only_the_last_error_lines_are_kept() {
        let errors =
            error_output_once_stopped(&shell("for i in $(seq 1 25); do echo line$i >&2; done"))
                .await;

        assert_eq!(errors.len(), 20);
        assert_eq!(errors.first().map(String::as_str), Some("line6"));
        assert_eq!(errors.last().map(String::as_str), Some("line25"));
    }

    #[tokio::test]
    async fn a_leftover_child_holding_the_error_output_does_not_block_the_stop() {
        let mut tree = started(&shell("(sleep 30 > /dev/null &); echo done"));
        let stopping = Instant::now();

        tree.stop().await.unwrap();

        assert!(stopping.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn stopping_lets_the_program_finish_on_its_own_once_its_input_is_closed() {
        assert_eq!(
            error_output_once_stopped(&shell("read line; echo bye >&2")).await,
            ["bye"]
        );
    }

    #[tokio::test]
    async fn stopping_asks_a_busy_program_to_terminate_before_killing_it() {
        let command =
            shell("trap 'echo terminated >&2; exit 0' TERM; while true; do sleep 0.05; done");

        assert!(
            error_output_once_stopped(&command)
                .await
                .contains(&"terminated".to_string())
        );
    }

    #[tokio::test]
    async fn stopping_kills_a_program_that_does_not_finish_in_time() {
        let mut tree = started(&shell("trap '' TERM; exec sleep 30 < /dev/null"));
        let stopping = Instant::now();

        tree.stop().await.unwrap();

        assert!(stopping.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn stopping_also_stops_the_programs_started_by_the_agent() {
        let dir = temp_dir("tree");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..shell("trap '' TERM; sleep 30 & echo $! > child; wait")
        };
        let mut tree = started(&command);
        let child = read_file(&dir.join("child")).await;

        tree.stop().await.unwrap();

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn stopping_kills_the_programs_left_behind_by_an_agent_that_finished() {
        let dir = temp_dir("leftover");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..shell(
                "sh -c \"trap '' TERM; exec sleep 30\" < /dev/null > /dev/null 2>&1 & echo $! > child; read line",
            )
        };
        let mut tree = started(&command);
        let child = read_file(&dir.join("child")).await;

        tree.stop().await.unwrap();

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn dropping_a_process_kills_the_programs_it_started() {
        let dir = temp_dir("drop");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..shell("sleep 30 & echo $! > child; wait")
        };
        let tree = started(&command);
        let child = read_file(&dir.join("child")).await;

        drop(tree);

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn stopping_twice_is_harmless() {
        let mut tree = started(&spec("cat", &[]));
        tree.stop().await.unwrap();

        assert!(tree.stop().await.is_ok());
    }

    #[test]
    fn a_group_left_with_dead_processes_only_counts_as_gone() {
        let only_zombies = io::Error::from_raw_os_error(libc::EPERM);

        assert!(already_gone(only_zombies).is_ok());
    }

    #[test]
    fn a_group_that_cannot_be_signalled_for_another_reason_is_an_error() {
        let refused = io::Error::from_raw_os_error(libc::EINVAL);

        assert!(already_gone(refused).is_err());
    }

    #[test]
    fn the_default_runner_gives_programs_a_few_seconds_to_stop() {
        assert_eq!(
            SystemProcessRunner::default().stop_grace,
            Duration::from_secs(3)
        );
    }

    async fn short(program: &str, args: &[&str]) -> io::Result<CommandOutput> {
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        run_to_end(program, &args, &std::env::temp_dir(), &[]).await
    }

    #[tokio::test]
    async fn a_short_command_gives_what_it_printed() {
        let output = short("git", &["--version"]).await.unwrap();

        assert!(
            output.success && output.stdout.starts_with("git version"),
            "{output:?}"
        );
    }

    #[tokio::test]
    async fn a_short_command_that_fails_gives_its_complaint() {
        let output = short("git", &["--no-such-option"]).await.unwrap();

        assert!(
            !output.success && output.stderr.contains("no-such-option"),
            "{output:?}"
        );
    }

    #[tokio::test]
    async fn a_missing_short_command_is_an_error() {
        assert!(short("julka-no-such-program", &[]).await.is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_short_command_cannot_ask_anything_on_a_terminal() {
        let output = short("sh", &["-c", "true < /dev/tty"]).await.unwrap();

        assert!(!output.success, "{output:?}");
    }
}
