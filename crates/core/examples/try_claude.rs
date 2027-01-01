use std::env;
use std::ops::ControlFlow;
use std::process::ExitCode;
use std::sync::Arc;

use julka_core::acp::Supervisor;
use julka_core::agent::{
    AgentEvent, AgentLaunch, SessionChange, SessionId, SessionOrder, SessionUpdate,
};
use julka_core::process::SystemProcessRunner;
use julka_core::providers::AgentProfile;
use julka_core::providers::claude::ClaudeAcp;
use julka_core::storage::Database;
use julka_core::tasks::SqliteConversations;
use tokio::sync::mpsc::UnboundedReceiver;

const SESSION: SessionId = SessionId(1);

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [project, prompt, answer] = args.as_slice() else {
        eprintln!("usage: try_claude <project folder> <prompt> <allow|deny>");
        return ExitCode::FAILURE;
    };
    let launch = AgentLaunch::in_dir(project);
    let Ok(database) = Database::in_memory() else {
        eprintln!("no database in memory");
        return ExitCode::FAILURE;
    };
    let (supervisor, mut updates) = Supervisor::new(
        SystemProcessRunner::default(),
        Arc::new(SqliteConversations::new(database)),
    );
    let command = ClaudeAcp::default().command(&launch);
    if let Err(error) = supervisor
        .start(
            SESSION,
            &command,
            ClaudeAcp::default().session_setup(&launch),
        )
        .await
    {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    let mut order = SessionOrder::SendPrompt {
        text: prompt.clone(),
    };
    loop {
        if let Err(error) = supervisor.order(SESSION, order) {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
        match next_order_after(&mut updates, answer).await {
            ControlFlow::Continue(next) => order = next,
            ControlFlow::Break(exit) => return exit,
        }
    }
}

async fn next_order_after(
    updates: &mut UnboundedReceiver<SessionUpdate>,
    answer: &str,
) -> ControlFlow<ExitCode, SessionOrder> {
    while let Some(update) = updates.recv().await {
        println!("{:?}", update.change);
        match update.change {
            SessionChange::Agent {
                event: AgentEvent::PermissionRequested { request_id, .. },
            } => return ControlFlow::Continue(answer_to(request_id, answer)),
            SessionChange::Agent {
                event: AgentEvent::PromptCompleted { .. },
            } => return ControlFlow::Continue(SessionOrder::Stop),
            SessionChange::Ended { .. } => return ControlFlow::Break(ExitCode::SUCCESS),
            SessionChange::Crashed { .. } => return ControlFlow::Break(ExitCode::FAILURE),
            _ => {}
        }
    }
    ControlFlow::Break(ExitCode::FAILURE)
}

fn answer_to(request_id: String, answer: &str) -> SessionOrder {
    match answer {
        "allow" => SessionOrder::Allow { request_id },
        _ => SessionOrder::Deny {
            request_id,
            message: String::new(),
        },
    }
}
