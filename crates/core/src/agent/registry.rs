use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::agent::{SessionId, SessionOrder, StartError, UnknownSession};

type Orders = HashMap<SessionId, UnboundedSender<SessionOrder>>;

#[derive(Clone, Default)]
pub(crate) struct SessionRegistry(Arc<Mutex<Orders>>);

impl SessionRegistry {
    pub(crate) fn reserve(
        &self,
        id: SessionId,
    ) -> Result<UnboundedReceiver<SessionOrder>, StartError> {
        let (orders, received) = unbounded_channel();
        match self.lock().entry(id) {
            Entry::Occupied(_) => Err(StartError::AlreadyRunning(id)),
            Entry::Vacant(free) => {
                free.insert(orders);
                Ok(received)
            }
        }
    }

    pub(crate) fn release(&self, id: SessionId) {
        self.lock().remove(&id);
    }

    pub(crate) fn order(&self, id: SessionId, order: SessionOrder) -> Result<(), UnknownSession> {
        self.lock()
            .get(&id)
            .and_then(|orders| orders.send(order).ok())
            .ok_or(UnknownSession(id))
    }

    pub(crate) fn clear(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Orders> {
        self.0.lock().expect("sessions lock")
    }
}
