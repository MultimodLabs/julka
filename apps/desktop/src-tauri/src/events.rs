use julka_core::agent::SessionUpdate;
use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event;
use tokio::sync::mpsc::UnboundedReceiver;

const BATCH_LIMIT: usize = 512;

#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct SessionsUpdated(Vec<SessionUpdate>);

pub async fn publish_updates(app: AppHandle, mut updates: UnboundedReceiver<SessionUpdate>) {
    while let Some(batch) = next_batch(&mut updates).await {
        if let Err(error) = SessionsUpdated(batch).emit(&app) {
            eprintln!("Session updates did not reach the window: {error}");
        }
    }
}

async fn next_batch(updates: &mut UnboundedReceiver<SessionUpdate>) -> Option<Vec<SessionUpdate>> {
    let mut batch = Vec::new();
    let received = updates.recv_many(&mut batch, BATCH_LIMIT).await;
    (received > 0).then_some(batch)
}

#[cfg(test)]
mod tests {
    use julka_core::agent::{AgentEvent, SessionChange, SessionId, SessionOrder};
    use serde_json::json;

    use super::*;

    fn update(seq: u32) -> SessionUpdate {
        SessionUpdate {
            session: SessionId(7),
            seq,
            change: SessionChange::Ended {
                error_output: vec![],
            },
        }
    }

    #[tokio::test]
    async fn updates_waiting_together_leave_as_one_batch() {
        let (sender, mut updates) = tokio::sync::mpsc::unbounded_channel();
        (1..=3).for_each(|seq| sender.send(update(seq)).unwrap());

        let batch = next_batch(&mut updates).await.unwrap();

        assert_eq!(batch.iter().map(|u| u.seq).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[tokio::test]
    async fn a_long_burst_is_split_into_bounded_batches() {
        let (sender, mut updates) = tokio::sync::mpsc::unbounded_channel();
        (1..=BATCH_LIMIT as u32 + 1).for_each(|seq| sender.send(update(seq)).unwrap());

        assert_eq!(next_batch(&mut updates).await.unwrap().len(), BATCH_LIMIT);
        assert_eq!(next_batch(&mut updates).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn no_batch_comes_once_every_sender_is_gone() {
        let (sender, mut updates) = tokio::sync::mpsc::unbounded_channel::<SessionUpdate>();
        drop(sender);

        assert_eq!(next_batch(&mut updates).await, None);
    }

    #[test]
    fn updates_reach_the_front_as_a_list_of_tagged_camel_case_json() {
        let updates = SessionsUpdated(vec![SessionUpdate {
            session: SessionId(7),
            seq: 3,
            change: SessionChange::Agent {
                event: AgentEvent::RequestCancelled {
                    request_id: "r1".into(),
                },
            },
        }]);

        assert_eq!(
            serde_json::to_value(updates).unwrap(),
            json!([{"session": 7, "seq": 3, "change": {"type": "agent", "event": {"type": "request_cancelled", "requestId": "r1"}}}])
        );
    }

    #[test]
    fn an_order_from_the_front_is_read_from_tagged_camel_case_json() {
        let order: SessionOrder =
            serde_json::from_value(json!({"type": "allow", "requestId": "r1"})).unwrap();

        assert_eq!(
            order,
            SessionOrder::Allow {
                request_id: "r1".into()
            }
        );
    }
}
