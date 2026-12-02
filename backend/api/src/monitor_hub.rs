//! `RoomEventHub` (S13, ADR-16, `docs/TRD.md` 6.11): an in-process
//! `tokio::sync::broadcast` channel per monitored room.
//!
//! - A room's channel exists only while somebody listens: it is created by
//!   the first [`RoomEventHub::subscribe`] and removed when the last
//!   [`RoomSubscription`] is dropped. A room without listeners costs a map
//!   lookup and nothing else.
//! - Publishers call [`RoomEventHub::send`] **after** their transaction
//!   commits, so a rolled-back change never reaches a dashboard.
//! - One app instance per school (ADR-01) makes an in-memory hub enough; a
//!   multi-instance setup would swap the source for `LISTEN/NOTIFY` without
//!   changing the SSE contract (ADR-16).

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use tokio::sync::broadcast::{self, Receiver, Sender, error::RecvError};
use uuid::Uuid;

use crate::routes::monitor::{MonitorParticipantEvent, MonitorRoomClosedEvent};

/// One event on a room channel; serialized as SSE by `routes::monitor`.
#[derive(Debug, Clone)]
pub enum MonitorEvent {
    Participant(MonitorParticipantEvent),
    RoomClosed(MonitorRoomClosedEvent),
    /// A room setting every row depends on changed (S15: the focus-violation
    /// limit was raised). The stream answers with a fresh snapshot.
    RoomUpdated,
}

type Channels = HashMap<Uuid, Sender<Arc<MonitorEvent>>>;

/// Shared, cheaply cloneable hub kept in `AppState`.
#[derive(Debug, Clone, Default)]
pub struct RoomEventHub {
    rooms: Arc<Mutex<Channels>>,
}

impl RoomEventHub {
    /// Buffered events per room before a slow listener lags (6.11).
    pub const CAPACITY: usize = 256;

    pub fn new() -> Self {
        Self::default()
    }

    /// The map lock is held only for map edits, never across an `.await`.
    /// A poisoned lock still holds a consistent map (every edit is a single
    /// insert/remove), so it is recovered instead of panicking.
    fn lock(&self) -> MutexGuard<'_, Channels> {
        self.rooms
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Joins the channel of `room_id`, creating it for the first listener.
    pub fn subscribe(&self, room_id: Uuid) -> RoomSubscription {
        let rx = {
            let mut rooms = self.lock();
            rooms
                .entry(room_id)
                .or_insert_with(|| broadcast::channel(Self::CAPACITY).0)
                .subscribe()
        };
        RoomSubscription {
            room_id,
            rx: Some(rx),
            hub: self.clone(),
        }
    }

    /// `true` while at least one dashboard listens to `room_id`. Publishers
    /// check this before reading the participant row.
    pub fn has_subscribers(&self, room_id: Uuid) -> bool {
        self.lock()
            .get(&room_id)
            .is_some_and(|tx| tx.receiver_count() > 0)
    }

    /// Broadcasts to every listener of `room_id`; returns how many received
    /// it (0 when nobody listens).
    pub fn send(&self, room_id: Uuid, event: MonitorEvent) -> usize {
        let tx = self.lock().get(&room_id).cloned();
        tx.and_then(|tx| tx.send(Arc::new(event)).ok()).unwrap_or(0)
    }

    /// Rooms that currently have a channel (tests and metrics).
    pub fn room_count(&self) -> usize {
        self.lock().len()
    }

    /// Drops the channel of `room_id` once nobody listens any more.
    fn release(&self, room_id: Uuid) {
        let mut rooms = self.lock();
        if rooms
            .get(&room_id)
            .is_some_and(|tx| tx.receiver_count() == 0)
        {
            rooms.remove(&room_id);
        }
    }
}

/// A dashboard's membership in one room channel. Dropping it leaves the
/// channel and removes the channel when this was the last listener.
#[derive(Debug)]
pub struct RoomSubscription {
    room_id: Uuid,
    rx: Option<Receiver<Arc<MonitorEvent>>>,
    hub: RoomEventHub,
}

impl RoomSubscription {
    pub fn room_id(&self) -> Uuid {
        self.room_id
    }

    /// Next event. Cancel-safe (`broadcast::Receiver::recv`), so it can sit
    /// in a `select!`. `Lagged` means events were lost: the stream answers
    /// with a fresh snapshot (6.11).
    pub async fn recv(&mut self) -> Result<Arc<MonitorEvent>, RecvError> {
        match self.rx.as_mut() {
            Some(rx) => rx.recv().await,
            None => Err(RecvError::Closed),
        }
    }
}

impl Drop for RoomSubscription {
    fn drop(&mut self) {
        // The receiver must be gone before counting the remaining ones.
        drop(self.rx.take());
        self.hub.release(self.room_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::monitor::MonitorRoomClosedEvent;
    use time::OffsetDateTime;

    fn closed(code: &str) -> MonitorEvent {
        MonitorEvent::RoomClosed(MonitorRoomClosedEvent {
            code: code.to_owned(),
            closed_at: OffsetDateTime::UNIX_EPOCH,
        })
    }

    #[tokio::test]
    async fn channel_lives_only_while_someone_listens() {
        let hub = RoomEventHub::new();
        let room = Uuid::now_v7();
        assert!(!hub.has_subscribers(room));
        assert_eq!(hub.send(room, closed("AAAAAA")), 0);
        assert_eq!(hub.room_count(), 0, "send never creates a channel");

        let a = hub.subscribe(room);
        let b = hub.subscribe(room);
        assert!(hub.has_subscribers(room));
        assert_eq!(hub.room_count(), 1);
        drop(a);
        assert_eq!(hub.room_count(), 1, "one listener left");
        drop(b);
        assert_eq!(hub.room_count(), 0, "last listener removes the channel");
        assert!(!hub.has_subscribers(room));
    }

    #[tokio::test]
    async fn events_reach_only_their_room() {
        let hub = RoomEventHub::new();
        let (r1, r2) = (Uuid::now_v7(), Uuid::now_v7());
        let mut s1 = hub.subscribe(r1);
        let mut s2 = hub.subscribe(r2);
        assert_eq!(hub.send(r1, closed("AAAAAA")), 1);
        match s1.recv().await.map(|e| (*e).clone()) {
            Ok(MonitorEvent::RoomClosed(e)) => assert_eq!(e.code, "AAAAAA"),
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            s2.rx.as_mut().map(|rx| rx.try_recv()),
            Some(Err(broadcast::error::TryRecvError::Empty))
        ));
    }

    #[tokio::test]
    async fn slow_listener_lags_after_capacity() {
        let hub = RoomEventHub::new();
        let room = Uuid::now_v7();
        let mut sub = hub.subscribe(room);
        for _ in 0..=RoomEventHub::CAPACITY {
            hub.send(room, closed("AAAAAA"));
        }
        assert!(matches!(sub.recv().await, Err(RecvError::Lagged(1))));
    }
}
