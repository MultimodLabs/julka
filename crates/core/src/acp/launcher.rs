use std::future::Future;
use std::io;

use agent_client_protocol::{ByteStreams, Client, DynConnectTo};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use crate::process::{AgentHandle, CommandSpec, ProcessTree, SystemProcessRunner};

pub trait AgentLauncher: Send + Sync + 'static {
    type Handle: AgentHandle;

    fn launch(
        &self,
        command: &CommandSpec,
    ) -> impl Future<Output = io::Result<(DynConnectTo<Client>, Self::Handle)>> + Send;

    fn warm_up(&self, _command: &CommandSpec) {}

    fn retire(&self) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

impl AgentLauncher for SystemProcessRunner {
    type Handle = ProcessTree;

    async fn launch(
        &self,
        command: &CommandSpec,
    ) -> io::Result<(DynConnectTo<Client>, ProcessTree)> {
        let (tree, stdin, stdout) = self.spawn(command)?;
        let transport = ByteStreams::new(stdin.compat_write(), stdout.compat());
        Ok((DynConnectTo::new(transport), tree))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use agent_client_protocol::v1::ConnectionTo;
    use agent_client_protocol::v1::schema::{CancelNotification, SessionNotification};
    use agent_client_protocol::{Agent, on_receive_notification};
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    fn launcher() -> SystemProcessRunner {
        SystemProcessRunner::with_stop_grace(Duration::from_millis(400))
    }

    fn shell(script: &str) -> CommandSpec {
        CommandSpec {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            env: vec![],
            cwd: std::env::temp_dir(),
        }
    }

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("julka-acp-{name}-{}", std::process::id()))
    }

    #[tokio::test]
    async fn messages_sent_to_the_agent_reach_its_input() {
        let received = temp_file("input");
        let (transport, mut handle) = launcher()
            .launch(&shell(&format!("cat > '{}'", received.display())))
            .await
            .unwrap();

        Client
            .v1()
            .connect_with(transport, async |agent: ConnectionTo<Agent>| {
                agent.send_notification(CancelNotification::new("s1"))
            })
            .await
            .unwrap();
        handle.stop().await.unwrap();

        let input = std::fs::read_to_string(&received).unwrap();
        std::fs::remove_file(&received).unwrap();
        assert!(input.contains(r#""method":"session/cancel""#));
    }

    #[tokio::test]
    async fn messages_from_the_agent_output_are_received() {
        let update = r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"hi"}}}}"#;
        let (transport, mut handle) = launcher()
            .launch(&shell(&format!("echo '{update}'; sleep 5")))
            .await
            .unwrap();
        let (seen, mut notifications) = unbounded_channel();

        Client
            .v1()
            .on_receive_notification(
                async move |notification: SessionNotification, _agent| {
                    let _ = seen.send(notification.session_id.to_string());
                    Ok(())
                },
                on_receive_notification!(),
            )
            .connect_with(transport, async |_agent: ConnectionTo<Agent>| {
                assert_eq!(notifications.recv().await, Some("s1".to_owned()));
                Ok(())
            })
            .await
            .unwrap();

        handle.stop().await.unwrap();
    }

    #[tokio::test]
    async fn the_agent_error_output_is_kept() {
        let (_transport, mut handle) = launcher()
            .launch(&shell("echo 'not logged in' >&2"))
            .await
            .unwrap();

        handle.stop().await.unwrap();

        assert_eq!(handle.error_output(), vec!["not logged in".to_owned()]);
    }

    #[tokio::test]
    async fn stopping_an_agent_twice_is_harmless() {
        let (_transport, mut handle) = launcher().launch(&shell("sleep 5")).await.unwrap();

        handle.stop().await.unwrap();

        assert!(handle.stop().await.is_ok());
    }

    #[tokio::test]
    async fn an_agent_that_cannot_start_is_an_error() {
        let missing = CommandSpec {
            program: "julka-no-such-agent".into(),
            ..shell("")
        };

        assert!(launcher().launch(&missing).await.is_err());
    }
}
