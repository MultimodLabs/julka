use std::collections::VecDeque;
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::task::JoinHandle;
use tokio::time::timeout;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
}

pub trait ProcessRunner {
    type Process: AgentProcess;

    fn start(
        &self,
        command: &CommandSpec,
    ) -> impl Future<Output = io::Result<Self::Process>> + Send;
}

pub trait AgentProcess: Send {
    fn read_line(&mut self) -> impl Future<Output = io::Result<Option<String>>> + Send;
    fn write_line(&mut self, line: &str) -> impl Future<Output = io::Result<()>> + Send;
    fn error_output(&self) -> Vec<String>;
    fn stop(&mut self) -> impl Future<Output = io::Result<()>> + Send;
}

pub trait AgentHandle: Send + 'static {
    fn error_output(&self) -> Vec<String>;
    fn stop(&mut self) -> impl Future<Output = io::Result<()>> + Send;
}

const KEPT_ERROR_LINES: usize = 20;
const READER_GRACE: Duration = Duration::from_millis(500);
const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(10);

pub struct SystemProcessRunner {
    stop_grace: Duration,
    write_timeout: Duration,
}

impl Default for SystemProcessRunner {
    fn default() -> Self {
        Self::with_stop_grace(Duration::from_secs(3))
    }
}

impl SystemProcessRunner {
    pub fn with_stop_grace(stop_grace: Duration) -> Self {
        Self {
            stop_grace,
            write_timeout: DEFAULT_WRITE_TIMEOUT,
        }
    }

    pub fn with_write_timeout(self, write_timeout: Duration) -> Self {
        Self {
            write_timeout,
            ..self
        }
    }
}

impl ProcessRunner for SystemProcessRunner {
    type Process = SystemProcess;

    async fn start(&self, command: &CommandSpec) -> io::Result<SystemProcess> {
        let (tree, stdin, stdout) = self.spawn(command)?;
        Ok(SystemProcess {
            tree,
            stdin: Some(stdin),
            output: read_lines_from(stdout),
            write_timeout: self.write_timeout,
        })
    }
}

impl SystemProcessRunner {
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
            error_reader: Some(error_reader),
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

fn resolve_program(command: &CommandSpec) -> PathBuf {
    let path = command
        .env
        .iter()
        .find(|(key, _)| is_path_variable(key))
        .map(|(_, value)| value.into())
        .or_else(|| std::env::var_os("PATH"));
    which::which_in(&command.program, path, &command.cwd)
        .unwrap_or_else(|_| command.program.clone().into())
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

fn read_lines_from(stdout: ChildStdout) -> OutputLines {
    let (lines, received) = unbounded_channel();
    let reader = tokio::spawn(async move {
        let mut stdout = BufReader::new(stdout);
        loop {
            let line = read_lossy_line(&mut stdout).await.transpose();
            let ended = !matches!(line, Some(Ok(_)));
            if let Some(line) = line {
                let _no_reader_left = lines.send(line);
            }
            if ended {
                break;
            }
        }
    });
    OutputLines { received, reader }
}

struct OutputLines {
    received: UnboundedReceiver<io::Result<String>>,
    reader: JoinHandle<()>,
}

#[cfg(unix)]
fn already_gone(error: io::Error) -> io::Result<()> {
    (error.raw_os_error() == Some(libc::ESRCH))
        .then_some(())
        .ok_or(error)
}

#[cfg(windows)]
fn already_gone(error: io::Error) -> io::Result<()> {
    Err(error)
}

async fn write_whole_line(stdin: &mut ChildStdin, line: &str) -> io::Result<()> {
    stdin.write_all(format!("{line}\n").as_bytes()).await?;
    stdin.flush().await
}

fn not_reading_input() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "the agent process is not reading its input",
    )
}

fn closed_input() -> io::Error {
    io::Error::new(
        io::ErrorKind::BrokenPipe,
        "the agent process input is closed",
    )
}

pub struct ProcessTree {
    child: Box<dyn ChildWrapper>,
    error_output: Arc<Mutex<VecDeque<String>>>,
    error_reader: Option<JoinHandle<()>>,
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
        if let Some(reader) = self.error_reader.as_mut() {
            let _ = timeout(READER_GRACE, reader).await;
        }
        self.error_reader = None;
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
        self.error_reader.iter().for_each(JoinHandle::abort);
    }
}

pub struct SystemProcess {
    tree: ProcessTree,
    stdin: Option<ChildStdin>,
    output: OutputLines,
    write_timeout: Duration,
}

impl SystemProcess {
    async fn finish_reading_output(&mut self) {
        let _ = timeout(READER_GRACE, &mut self.output.reader).await;
        self.output.reader.abort();
    }
}

impl AgentProcess for SystemProcess {
    async fn read_line(&mut self) -> io::Result<Option<String>> {
        let line = self.output.received.recv().await.transpose()?;
        if line.is_none() {
            self.tree.finish_reading_errors().await;
        }
        Ok(line)
    }

    async fn write_line(&mut self, line: &str) -> io::Result<()> {
        let stdin = self.stdin.as_mut().ok_or_else(closed_input)?;
        let written = timeout(self.write_timeout, write_whole_line(stdin, line)).await;
        written.unwrap_or_else(|_| {
            self.stdin = None;
            Err(not_reading_input())
        })
    }

    fn error_output(&self) -> Vec<String> {
        self.tree.error_output()
    }

    async fn stop(&mut self) -> io::Result<()> {
        if self.tree.stopped {
            return Ok(());
        }
        self.stdin.take();
        self.tree.stop().await?;
        self.finish_reading_output().await;
        Ok(())
    }
}

impl Drop for SystemProcess {
    fn drop(&mut self) {
        self.output.reader.abort();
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

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("julka-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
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
    async fn a_written_line_reaches_the_program() {
        let mut process = runner().start(&spec("cat", &[])).await.unwrap();

        process.write_line("hello").await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("hello".into()));
    }

    #[tokio::test]
    async fn reading_after_the_program_ends_gives_nothing() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "echo one"]))
            .await
            .unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("one".into()));
        assert_eq!(process.read_line().await.unwrap(), None);
    }

    #[tokio::test]
    async fn windows_line_endings_are_removed() {
        let mut process = runner()
            .start(&spec("sh", &["-c", r"printf 'one\r\n'"]))
            .await
            .unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("one".into()));
    }

    #[tokio::test]
    async fn output_that_is_not_utf8_is_still_read() {
        let mut process = runner()
            .start(&spec("sh", &["-c", r"printf '\377ok\n'"]))
            .await
            .unwrap();

        assert_eq!(
            process.read_line().await.unwrap(),
            Some("\u{FFFD}ok".into())
        );
    }

    #[tokio::test]
    async fn the_program_gets_its_environment() {
        let command = CommandSpec {
            env: vec![("JULKA_ACCOUNT".into(), "claude-b".into())],
            ..spec("sh", &["-c", "echo $JULKA_ACCOUNT"])
        };

        let mut process = runner().start(&command).await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("claude-b".into()));
    }

    #[tokio::test]
    async fn the_program_runs_in_its_working_directory() {
        let dir = temp_dir("cwd");
        fs::write(dir.join("marker.txt"), "inside\n").unwrap();
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec("cat", &["marker.txt"])
        };

        let mut process = runner().start(&command).await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("inside".into()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_program_is_found_relative_to_its_working_directory() {
        let dir = temp_dir("relative");
        let script = dir.join("tool.sh");
        fs::write(&script, "#!/bin/sh\necho from-tool\n").unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&script)
            .status()
            .unwrap();
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec("./tool.sh", &[])
        };

        let mut process = runner().start(&command).await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("from-tool".into()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_program_is_found_in_the_path_given_to_it() {
        let dir = temp_dir("path");
        let script = dir.join("julka-test-tool");
        fs::write(&script, "#!/bin/sh\necho from-path\n").unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&script)
            .status()
            .unwrap();
        let command = CommandSpec {
            env: vec![("PATH".into(), format!("{}:/usr/bin:/bin", dir.display()))],
            ..spec("julka-test-tool", &[])
        };

        let mut process = runner().start(&command).await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("from-path".into()));
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_missing_program_cannot_start() {
        assert!(
            runner()
                .start(&spec("julka-program-that-does-not-exist", &[]))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn error_output_is_kept_once_the_program_ends() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "echo 'Not logged in' >&2"]))
            .await
            .unwrap();

        assert_eq!(process.read_line().await.unwrap(), None);
        assert_eq!(process.error_output(), vec!["Not logged in".to_string()]);
    }

    #[tokio::test]
    async fn error_output_that_is_not_utf8_is_still_kept() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &["-c", r"printf '\377bad\n' >&2; echo good >&2"],
            ))
            .await
            .unwrap();

        process.read_line().await.unwrap();

        assert_eq!(
            process.error_output(),
            vec!["\u{FFFD}bad".to_string(), "good".to_string()]
        );
    }

    #[tokio::test]
    async fn only_the_last_error_lines_are_kept() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &["-c", "for i in $(seq 1 25); do echo line$i >&2; done"],
            ))
            .await
            .unwrap();

        process.read_line().await.unwrap();

        let errors = process.error_output();
        assert_eq!(errors.len(), 20);
        assert_eq!(errors.first().map(String::as_str), Some("line6"));
        assert_eq!(errors.last().map(String::as_str), Some("line25"));
    }

    #[tokio::test]
    async fn a_leftover_child_holding_the_error_output_does_not_block_the_end() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "(sleep 30 > /dev/null &); echo done"]))
            .await
            .unwrap();
        let started = Instant::now();

        assert_eq!(process.read_line().await.unwrap(), Some("done".into()));
        assert_eq!(process.read_line().await.unwrap(), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn late_error_output_survives_a_cancelled_read_at_the_end() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "exec 1>&-; sleep 0.2; echo late >&2"]))
            .await
            .unwrap();

        assert!(
            timeout(Duration::from_millis(50), process.read_line())
                .await
                .is_err()
        );
        assert_eq!(process.read_line().await.unwrap(), None);

        assert_eq!(process.error_output(), vec!["late".to_string()]);
    }

    #[tokio::test]
    async fn stopping_lets_the_program_finish_on_its_own() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "read line; echo bye >&2"]))
            .await
            .unwrap();

        process.stop().await.unwrap();

        assert_eq!(process.error_output(), vec!["bye".to_string()]);
    }

    #[tokio::test]
    async fn an_agent_writing_a_lot_while_stopping_can_still_finish_on_its_own() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &[
                    "-c",
                    "read line; head -c 300000 /dev/zero | tr '\\0' a; echo; echo bye >&2",
                ],
            ))
            .await
            .unwrap();

        process.stop().await.unwrap();

        assert_eq!(process.error_output(), vec!["bye".to_string()]);
    }

    #[tokio::test]
    async fn stopping_asks_a_busy_program_to_terminate_before_killing_it() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &[
                    "-c",
                    "trap 'echo terminated >&2; exit 0' TERM; while true; do sleep 0.05; done",
                ],
            ))
            .await
            .unwrap();

        process.stop().await.unwrap();

        assert!(process.error_output().contains(&"terminated".to_string()));
    }

    #[tokio::test]
    async fn stopping_kills_a_program_that_does_not_finish_in_time() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &["-c", "trap '' TERM; exec sleep 30 < /dev/null"],
            ))
            .await
            .unwrap();
        let started = Instant::now();

        process.stop().await.unwrap();

        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn stopping_also_stops_the_programs_started_by_the_agent() {
        let dir = temp_dir("tree");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec(
                "sh",
                &["-c", "trap '' TERM; sleep 30 & echo $! > child; wait"],
            )
        };
        let mut process = runner().start(&command).await.unwrap();
        let child = read_file(&dir.join("child")).await;

        process.stop().await.unwrap();

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn stopping_kills_the_programs_left_behind_by_an_agent_that_finished() {
        let dir = temp_dir("leftover");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec(
                "sh",
                &[
                    "-c",
                    "sh -c \"trap '' TERM; exec sleep 30\" < /dev/null > /dev/null 2>&1 & echo $! > child; read line",
                ],
            )
        };
        let mut process = runner().start(&command).await.unwrap();
        let child = read_file(&dir.join("child")).await;

        process.stop().await.unwrap();

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_large_prompt_reaches_an_agent_that_is_busy_writing() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &[
                    "-c",
                    "head -c 300000 /dev/zero | tr '\\0' a; echo; head -c 1000000 | wc -c",
                ],
            ))
            .await
            .unwrap();
        let prompt = "b".repeat(999_999);

        let received = timeout(Duration::from_secs(10), async {
            process.write_line(&prompt).await.unwrap();
            process.read_line().await.unwrap();
            process.read_line().await.unwrap()
        })
        .await
        .expect("the prompt and the output block each other");

        assert_eq!(
            received.map(|count| count.trim().to_owned()),
            Some("1000000".into())
        );
    }

    #[tokio::test]
    async fn a_line_cut_by_a_cancelled_read_is_not_lost() {
        let mut process = runner()
            .start(&spec(
                "sh",
                &["-c", "printf 'first '; sleep 0.3; echo half"],
            ))
            .await
            .unwrap();

        assert!(
            timeout(Duration::from_millis(100), process.read_line())
                .await
                .is_err()
        );

        assert_eq!(
            process.read_line().await.unwrap(),
            Some("first half".into())
        );
    }

    #[tokio::test]
    async fn dropping_a_process_kills_the_programs_it_started() {
        let dir = temp_dir("drop");
        let command = CommandSpec {
            cwd: dir.clone(),
            ..spec("sh", &["-c", "sleep 30 & echo $! > child; wait"])
        };
        let process = runner().start(&command).await.unwrap();
        let child = read_file(&dir.join("child")).await;

        drop(process);

        wait_until(|| !is_running(&child)).await;
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_stopped_program_produces_no_more_output() {
        let mut process = runner().start(&spec("cat", &[])).await.unwrap();

        process.stop().await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), None);
    }

    #[tokio::test]
    async fn writing_to_a_stopped_program_fails() {
        let mut process = runner().start(&spec("cat", &[])).await.unwrap();
        process.stop().await.unwrap();

        assert!(process.write_line("too late").await.is_err());
    }

    #[tokio::test]
    async fn writing_to_a_program_that_has_ended_fails() {
        let mut process = runner().start(&spec("true", &[])).await.unwrap();
        while process.read_line().await.unwrap().is_some() {}

        assert!(process.write_line("too late").await.is_err());
    }

    #[tokio::test]
    async fn the_last_lines_of_a_stopped_program_can_still_be_read() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "read line; echo last"]))
            .await
            .unwrap();

        process.stop().await.unwrap();

        assert_eq!(process.read_line().await.unwrap(), Some("last".into()));
        assert_eq!(process.read_line().await.unwrap(), None);
    }

    #[tokio::test]
    async fn writing_to_a_program_that_does_not_read_gives_up() {
        let mut process = SystemProcessRunner::with_stop_grace(Duration::from_millis(400))
            .with_write_timeout(Duration::from_millis(100))
            .start(&spec("sleep", &["30"]))
            .await
            .unwrap();
        let prompt = "b".repeat(1_000_000);

        let refused = process.write_line(&prompt).await.unwrap_err();

        assert_eq!(refused.kind(), io::ErrorKind::TimedOut);
        assert!(process.write_line("next").await.is_err());
    }

    #[tokio::test]
    async fn stopping_twice_is_harmless() {
        let mut process = runner().start(&spec("cat", &[])).await.unwrap();
        process.stop().await.unwrap();

        assert!(process.stop().await.is_ok());
    }

    #[tokio::test]
    async fn a_program_can_be_stopped_after_its_output_ended() {
        let mut process = runner()
            .start(&spec("sh", &["-c", "echo one"]))
            .await
            .unwrap();
        while process.read_line().await.unwrap().is_some() {}

        assert!(process.stop().await.is_ok());
    }

    #[test]
    fn the_default_runner_gives_programs_a_few_seconds_to_stop() {
        assert_eq!(
            SystemProcessRunner::default().stop_grace,
            Duration::from_secs(3)
        );
    }

    #[test]
    fn the_default_runner_waits_a_while_for_programs_to_read_their_input() {
        assert_eq!(
            SystemProcessRunner::default().write_timeout,
            Duration::from_secs(10)
        );
    }
}
