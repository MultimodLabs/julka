use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{Notify, watch};

use crate::agent::{
    AgentEvent, Owner, RunningSession, SessionChange, SessionId, SessionOrder, SessionUpdate,
    StartError, UnknownSession,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) project: PathBuf,
    pub(crate) working_dir: PathBuf,
    pub(crate) resumed: Option<String>,
    pub(crate) owner: Option<Owner>,
}

struct Slot {
    orders: UnboundedSender<SessionOrder>,
    place: Place,
    changes: Vec<SessionChange>,
    seq: u32,
}

impl Slot {
    fn record(&mut self, change: SessionChange) -> u32 {
        self.seq = self.seq.saturating_add(1);
        match (self.changes.last_mut(), change) {
            (
                Some(SessionChange::Agent {
                    event: AgentEvent::AssistantText { text: kept },
                }),
                SessionChange::Agent {
                    event: AgentEvent::AssistantText { text },
                },
            ) => kept.push_str(&text),
            (_, change) => self.changes.push(change),
        }
        self.seq
    }
}

type Slots = HashMap<SessionId, Slot>;

struct Sessions {
    slots: Mutex<Slots>,
    emptied: Notify,
    closing: watch::Sender<bool>,
}

#[derive(Clone)]
pub(crate) struct SessionRegistry(Arc<Sessions>);

impl Default for SessionRegistry {
    fn default() -> Self {
        Self(Arc::new(Sessions {
            slots: Mutex::default(),
            emptied: Notify::new(),
            closing: watch::Sender::new(false),
        }))
    }
}

impl SessionRegistry {
    pub(crate) fn reserve(
        &self,
        id: SessionId,
        place: Place,
        limit: usize,
    ) -> Result<UnboundedReceiver<SessionOrder>, StartError> {
        let mut slots = self.lock();
        if *self.0.closing.borrow() {
            return Err(StartError::ShuttingDown);
        }
        if slots.contains_key(&id) {
            return Err(StartError::AlreadyRunning(id));
        }
        if let Some(busy) = place.owner.map(|owner| owner.task).filter(|task| {
            slots
                .values()
                .any(|slot| slot.place.owner.map(|owner| owner.task) == Some(*task))
        }) {
            return Err(StartError::TaskBusy(busy));
        }
        if slots.len() >= limit {
            return Err(StartError::LimitReached { limit });
        }
        let (orders, received) = unbounded_channel();
        slots.insert(
            id,
            Slot {
                orders,
                place,
                changes: Vec::new(),
                seq: 0,
            },
        );
        Ok(received)
    }

    pub(crate) fn release(&self, id: SessionId) {
        let mut slots = self.lock();
        slots.remove(&id);
        if slots.is_empty() {
            self.0.emptied.notify_waiters();
        }
    }

    pub(crate) fn order(&self, id: SessionId, order: SessionOrder) -> Result<(), UnknownSession> {
        self.lock()
            .get(&id)
            .and_then(|slot| slot.orders.send(order).ok())
            .ok_or(UnknownSession(id))
    }

    pub(crate) fn publish(
        &self,
        id: SessionId,
        change: SessionChange,
        updates: &UnboundedSender<SessionUpdate>,
    ) {
        let mut slots = self.lock();
        let seq = slots
            .get_mut(&id)
            .map_or(0, |slot| slot.record(change.clone()));
        let _nobody_listening = updates.send(SessionUpdate {
            session: id,
            seq,
            change,
        });
    }

    pub(crate) fn record(&self, id: SessionId, change: SessionChange) {
        let _ = self.lock().get_mut(&id).map(|slot| slot.record(change));
    }

    pub(crate) fn running(&self) -> Vec<RunningSession> {
        let mut running: Vec<RunningSession> = self
            .lock()
            .iter()
            .map(|(id, slot)| RunningSession {
                id: *id,
                project: slot.place.project.clone(),
                working_dir: slot.place.working_dir.clone(),
                resumed: slot.place.resumed.clone(),
                owner: slot.place.owner,
                changes: slot.changes.clone(),
                seq: slot.seq,
            })
            .collect();
        running.sort_by_key(|session| session.id.0);
        running
    }

    pub(crate) fn close(&self) {
        let slots = self.lock();
        self.0.closing.send_replace(true);
        for slot in slots.values() {
            let _ = slot.orders.send(SessionOrder::Stop);
        }
    }

    pub(crate) async fn until_closing(&self) {
        let _ = self
            .0
            .closing
            .subscribe()
            .wait_for(|closing| *closing)
            .await;
    }

    pub(crate) async fn until_empty(&self) {
        loop {
            let emptied = self.0.emptied.notified();
            if self.lock().is_empty() {
                return;
            }
            emptied.await;
        }
    }

    #[cfg(test)]
    pub(crate) fn contains(&self, id: SessionId) -> bool {
        self.lock().contains_key(&id)
    }

    pub(crate) fn clear(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Slots> {
        self.0.slots.lock().expect("sessions lock")
    }
}
