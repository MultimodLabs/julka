use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::{Client, DynConnectTo};

use crate::acp::AgentLauncher;
use crate::process::{AgentHandle, CommandSpec};

struct Spare<H> {
    command: CommandSpec,
    transport: DynConnectTo<Client>,
    handle: H,
}

struct Ahead<H> {
    spare: Option<Spare<H>>,
    warming: bool,
    retired: bool,
}

impl<H> Default for Ahead<H> {
    fn default() -> Self {
        Self {
            spare: None,
            warming: false,
            retired: false,
        }
    }
}

impl<H: AgentHandle> Ahead<H> {
    fn take(&mut self, wanted: &CommandSpec) -> Option<(DynConnectTo<Client>, H)> {
        let mut ready = self.spare.take_if(|spare| spare.command == *wanted)?;
        if ready.handle.has_exited() {
            return None;
        }
        Some((ready.transport, ready.handle))
    }

    fn needs(&self, command: &CommandSpec) -> bool {
        let ready = self
            .spare
            .as_ref()
            .is_some_and(|spare| spare.command == *command);
        !(self.retired || self.warming || ready)
    }
}

pub struct WarmLauncher<L: AgentLauncher> {
    inner: Arc<L>,
    ahead: Arc<Mutex<Ahead<L::Handle>>>,
    spare_dir: PathBuf,
}

impl<L: AgentLauncher> WarmLauncher<L> {
    pub fn new(inner: L) -> Self {
        Self::in_dir(inner, std::env::temp_dir())
    }

    pub(crate) fn in_dir(inner: L, spare_dir: impl Into<PathBuf>) -> Self {
        Self {
            inner: Arc::new(inner),
            ahead: Arc::default(),
            spare_dir: spare_dir.into(),
        }
    }

    fn spare_command(&self, command: &CommandSpec) -> CommandSpec {
        CommandSpec {
            cwd: self.spare_dir.clone(),
            ..command.clone()
        }
    }
}

impl<L: AgentLauncher> AgentLauncher for WarmLauncher<L> {
    type Handle = L::Handle;

    async fn launch(&self, command: &CommandSpec) -> io::Result<(DynConnectTo<Client>, L::Handle)> {
        let ready = self
            .ahead
            .lock()
            .unwrap()
            .take(&self.spare_command(command));
        let launched = match ready {
            Some(ready) => Ok(ready),
            None => self.inner.launch(command).await,
        };
        self.warm_up(command);
        launched
    }

    fn warm_up(&self, command: &CommandSpec) {
        let command = self.spare_command(command);
        {
            let mut ahead = self.ahead.lock().unwrap();
            if !ahead.needs(&command) {
                return;
            }
            ahead.warming = true;
        }
        let inner = self.inner.clone();
        let ahead = self.ahead.clone();
        tokio::spawn(async move {
            let launched = inner.launch(&command).await;
            let mut ahead = ahead.lock().unwrap();
            ahead.warming = false;
            if let (Ok((transport, handle)), false) = (launched, ahead.retired) {
                ahead.spare = Some(Spare {
                    command,
                    transport,
                    handle,
                });
            }
        });
    }

    async fn retire(&self) {
        let spare = {
            let mut ahead = self.ahead.lock().unwrap();
            ahead.retired = true;
            ahead.spare.take()
        };
        if let Some(mut spare) = spare {
            let _ = spare.handle.stop().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use agent_client_protocol::{Channel, Client, DynConnectTo};
    use tokio::sync::Notify;
    use tokio::time::timeout;

    use super::*;
    use crate::acp::AgentLauncher;
    use crate::process::{AgentHandle, CommandSpec};

    #[derive(Debug, Default)]
    struct Started {
        cwd: PathBuf,
        stopped: bool,
        exited: bool,
    }

    #[derive(Clone, Default)]
    struct Recording {
        started: Arc<Mutex<Vec<Arc<Mutex<Started>>>>>,
        gate: Option<Arc<Notify>>,
    }

    impl Recording {
        fn held() -> Self {
            Self {
                gate: Some(Arc::default()),
                ..Self::default()
            }
        }

        fn release(&self) {
            self.gate.as_ref().unwrap().notify_one();
        }

        fn count(&self) -> usize {
            self.started.lock().unwrap().len()
        }

        fn stopped(&self) -> Vec<bool> {
            self.started
                .lock()
                .unwrap()
                .iter()
                .map(|started| started.lock().unwrap().stopped)
                .collect()
        }

        fn exit_first(&self) {
            self.started.lock().unwrap()[0].lock().unwrap().exited = true;
        }
    }

    struct Recorded(Arc<Mutex<Started>>);

    impl Recorded {
        fn cwd(&self) -> PathBuf {
            self.0.lock().unwrap().cwd.clone()
        }
    }

    impl AgentHandle for Recorded {
        fn error_output(&self) -> Vec<String> {
            vec![]
        }

        fn has_exited(&mut self) -> bool {
            self.0.lock().unwrap().exited
        }

        async fn stop(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().stopped = true;
            Ok(())
        }
    }

    impl AgentLauncher for Recording {
        type Handle = Recorded;

        async fn launch(
            &self,
            command: &CommandSpec,
        ) -> io::Result<(DynConnectTo<Client>, Recorded)> {
            let started = Arc::new(Mutex::new(Started {
                cwd: command.cwd.clone(),
                ..Started::default()
            }));
            self.started.lock().unwrap().push(started.clone());
            if let Some(gate) = &self.gate {
                gate.notified().await;
            }
            let (client, _agent) = Channel::duplex();
            Ok((DynConnectTo::new(client), Recorded(started)))
        }
    }

    fn command(account: &str, cwd: &str) -> CommandSpec {
        CommandSpec {
            program: "node".into(),
            args: vec!["adapter.js".into()],
            env: vec![("CLAUDE_CONFIG_DIR".into(), account.into())],
            cwd: cwd.into(),
        }
    }

    fn warm(recording: &Recording) -> WarmLauncher<Recording> {
        WarmLauncher::in_dir(recording.clone(), "/spare")
    }

    async fn wait_until(mut condition: impl FnMut() -> bool) {
        timeout(Duration::from_secs(5), async {
            while !condition() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }

    fn has_spare(launcher: &WarmLauncher<Recording>) -> bool {
        launcher.ahead.lock().unwrap().spare.is_some()
    }

    async fn warmed(recording: &Recording) -> WarmLauncher<Recording> {
        let launcher = warm(recording);
        launcher.warm_up(&command("/work", "/home"));
        wait_until(|| has_spare(&launcher)).await;
        launcher
    }

    #[tokio::test]
    async fn a_session_gets_the_agent_started_ahead_for_it() {
        let recording = Recording::default();
        let launcher = warmed(&recording).await;

        let (_, handle) = launcher.launch(&command("/work", "/repo")).await.unwrap();

        assert_eq!(handle.cwd(), PathBuf::from("/spare"));
        assert!(handle.error_output().is_empty());
    }

    #[tokio::test]
    async fn the_next_session_finds_a_new_agent_ready() {
        let recording = Recording::default();
        let launcher = warm(&recording);

        let (_, first) = launcher.launch(&command("/work", "/repo")).await.unwrap();
        wait_until(|| has_spare(&launcher)).await;
        let (_, second) = launcher.launch(&command("/work", "/other")).await.unwrap();

        assert_eq!(first.cwd(), PathBuf::from("/repo"));
        assert_eq!(second.cwd(), PathBuf::from("/spare"));
    }

    #[tokio::test]
    async fn another_account_does_not_get_the_agent_of_the_first() {
        let recording = Recording::default();
        let launcher = warmed(&recording).await;

        let (_, handle) = launcher
            .launch(&command("/personal", "/repo"))
            .await
            .unwrap();

        assert_eq!(handle.cwd(), PathBuf::from("/repo"));
    }

    #[tokio::test]
    async fn an_agent_that_quit_while_waiting_is_not_handed_out() {
        let recording = Recording::default();
        let launcher = warmed(&recording).await;
        recording.exit_first();

        let (_, handle) = launcher.launch(&command("/work", "/repo")).await.unwrap();

        assert_eq!(handle.cwd(), PathBuf::from("/repo"));
    }

    #[tokio::test]
    async fn an_agent_already_waiting_is_not_started_twice() {
        let recording = Recording::default();
        let launcher = warmed(&recording).await;

        launcher.warm_up(&command("/work", "/home"));

        assert_eq!(recording.count(), 1);
    }

    #[tokio::test]
    async fn only_one_agent_is_started_ahead_at_a_time() {
        let recording = Recording::held();
        let launcher = warm(&recording);
        launcher.warm_up(&command("/work", "/home"));
        wait_until(|| recording.count() == 1).await;

        launcher.warm_up(&command("/work", "/home"));
        recording.release();

        wait_until(|| has_spare(&launcher)).await;
        assert_eq!(recording.count(), 1);
    }

    #[tokio::test]
    async fn the_agent_ahead_waits_in_the_temporary_folder() {
        let launcher = WarmLauncher::new(Recording::default());

        let spare = launcher.spare_command(&command("/work", "/home"));

        assert_eq!(spare.cwd, std::env::temp_dir());
    }

    #[tokio::test]
    async fn retiring_stops_the_agent_kept_ahead() {
        let recording = Recording::default();
        let launcher = warmed(&recording).await;

        launcher.retire().await;

        assert_eq!(recording.stopped(), [true]);
    }

    #[tokio::test]
    async fn an_agent_still_starting_when_retired_is_not_kept() {
        let recording = Recording::held();
        let launcher = warm(&recording);
        launcher.warm_up(&command("/work", "/home"));
        wait_until(|| recording.count() == 1).await;

        launcher.retire().await;
        recording.release();

        wait_until(|| !launcher.ahead.lock().unwrap().warming).await;
        assert!(!has_spare(&launcher));
    }

    #[tokio::test]
    async fn nothing_is_started_ahead_once_retired() {
        let recording = Recording::default();
        let launcher = warm(&recording);
        launcher.retire().await;

        launcher.warm_up(&command("/work", "/home"));

        assert_eq!(recording.count(), 0);
    }
}
