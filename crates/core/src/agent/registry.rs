use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{Notify, watch};

use crate::agent::{SessionId, SessionOrder, StartError, UnknownSession};

type Orders = HashMap<SessionId, UnboundedSender<SessionOrder>>;

struct Sessions {
    orders: Mutex<Orders>,
    emptied: Notify,
    closing: watch::Sender<bool>,
}

#[derive(Clone)]
pub(crate) struct SessionRegistry(Arc<Sessions>);

impl Default for SessionRegistry {
    fn default() -> Self {
        Self(Arc::new(Sessions {
            orders: Mutex::default(),
            emptied: Notify::new(),
            closing: watch::Sender::new(false),
        }))
    }
}

impl SessionRegistry {
    pub(crate) fn reserve(
        &self,
        id: SessionId,
    ) -> Result<UnboundedReceiver<SessionOrder>, StartError> {
        let mut sessions = self.lock();
        if *self.0.closing.borrow() {
            return Err(StartError::ShuttingDown);
        }
        let (orders, received) = unbounded_channel();
        match sessions.entry(id) {
            Entry::Occupied(_) => Err(StartError::AlreadyRunning(id)),
            Entry::Vacant(free) => {
                free.insert(orders);
                Ok(received)
            }
        }
    }

    pub(crate) fn release(&self, id: SessionId) {
        let mut orders = self.lock();
        orders.remove(&id);
        if orders.is_empty() {
            self.0.emptied.notify_waiters();
        }
    }

    pub(crate) fn order(&self, id: SessionId, order: SessionOrder) -> Result<(), UnknownSession> {
        self.lock()
            .get(&id)
            .and_then(|orders| orders.send(order).ok())
            .ok_or(UnknownSession(id))
    }

    pub(crate) fn close(&self) {
        let sessions = self.lock();
        self.0.closing.send_replace(true);
        for orders in sessions.values() {
            let _ = orders.send(SessionOrder::Stop);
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

    #[cfg(test)]
    pub(crate) fn contains(&self, id: SessionId) -> bool {
        self.lock().contains_key(&id)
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

    pub(crate) fn clear(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Orders> {
        self.0.orders.lock().expect("sessions lock")
    }
}
