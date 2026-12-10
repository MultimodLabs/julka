use julka_core::agent::SessionUpdate;
use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event;
use tokio::sync::mpsc::UnboundedReceiver;

#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct SessionUpdated(SessionUpdate);

pub async fn publish_updates(app: AppHandle, mut updates: UnboundedReceiver<SessionUpdate>) {
    while let Some(update) = updates.recv().await {
        if let Err(error) = SessionUpdated(update).emit(&app) {
            eprintln!("A session update did not reach the window: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use julka_core::agent::{AgentEvent, SessionChange, SessionId, SessionOrder};
    use serde_json::json;

    use super::*;

    #[test]
    fn an_update_reaches_the_front_as_tagged_camel_case_json() {
        let update = SessionUpdated(SessionUpdate {
            session: SessionId(7),
            seq: 3,
            change: SessionChange::Agent {
                event: AgentEvent::RequestCancelled {
                    request_id: "r1".into(),
                },
            },
        });

        assert_eq!(
            serde_json::to_value(update).unwrap(),
            json!({"session": 7, "seq": 3, "change": {"type": "agent", "event": {"type": "request_cancelled", "requestId": "r1"}}})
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
